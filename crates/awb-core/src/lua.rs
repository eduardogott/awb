//! Sandboxed Lua 5.4 for plugins and advanced rule conditions.
//!
//! Scripts only get the `string`, `table`, `math` and `utf8` libraries plus a
//! small `awb` helper table; there is no file, OS, network, `require`,
//! `load`/`dofile` or debug access. Each engine has a memory cap and every
//! call has a time budget, so a runaway script fails instead of hanging.
//!
//! ## Plugin interface
//!
//! A plugin is a Lua file that defines any of:
//!
//! ```lua
//! -- Return a reason (string) to skip the page, or nil to continue.
//! function skip(text, page) end
//! -- Return the new text (or nil to leave it unchanged).
//! function transform(text, page) end
//! ```
//!
//! `page` has `title`, `namespace`, `categories`, `templates` and `username`.
//! Helpers: `awb.find(text, re)`, `awb.match(text, re)` (captures table or
//! nil), `awb.gsub(text, re, replacement[, max])` (→ text, count; .NET-style
//! `$1`), `awb.log(message)`.

use crate::process::PageContext;
use crate::rules::normalize_replacement;
use fancy_regex::Regex;
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const CALL_BUDGET: Duration = Duration::from_secs(2);

/// A Lua plugin as stored and passed around (the code is the source text).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Plugin {
    pub name: String,
    pub enabled: bool,
    pub code: String,
}

struct LoadedPlugin {
    name: String,
    skip: Option<Function>,
    transform: Option<Function>,
}

pub struct LuaEngine {
    lua: Lua,
    deadline: Rc<Cell<Instant>>,
    logs: Rc<RefCell<Vec<String>>>,
    plugins: Vec<LoadedPlugin>,
}

fn err(e: mlua::Error) -> String {
    // Keep the first line: Lua tracebacks are noisy and point into our glue.
    e.to_string().lines().next().unwrap_or("Lua error").to_owned()
}

fn regex(pattern: &str) -> mlua::Result<Regex> {
    Regex::new(pattern).map_err(|e| mlua::Error::runtime(format!("invalid regex: {e}")))
}

impl LuaEngine {
    pub fn new(ctx: &PageContext) -> Result<Self, String> {
        let lua = Lua::new_with(StdLib::STRING | StdLib::TABLE | StdLib::MATH | StdLib::UTF8, LuaOptions::default())
            .map_err(err)?;
        lua.set_memory_limit(MEMORY_LIMIT).map_err(err)?;

        let deadline = Rc::new(Cell::new(Instant::now() + CALL_BUDGET));
        let d = deadline.clone();
        lua.set_hook(HookTriggers::new().every_nth_instruction(10_000), move |_, _| {
            if Instant::now() > d.get() {
                Err(mlua::Error::runtime("time limit exceeded"))
            } else {
                Ok(VmState::Continue)
            }
        })
        .map_err(err)?;

        let globals = lua.globals();
        for name in ["dofile", "loadfile", "load", "require", "collectgarbage", "print"] {
            globals.set(name, Value::Nil).map_err(err)?;
        }

        let logs = Rc::new(RefCell::new(Vec::new()));
        let awb = lua.create_table().map_err(err)?;
        awb.set(
            "find",
            lua.create_function(|_, (text, re): (String, String)| {
                regex(&re)?.is_match(&text).map_err(mlua::Error::external)
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        awb.set(
            "match",
            lua.create_function(|lua, (text, re): (String, String)| {
                let re = regex(&re)?;
                match re.captures(&text).map_err(mlua::Error::external)? {
                    None => Ok(Value::Nil),
                    Some(caps) => {
                        let t = lua.create_table()?;
                        for (i, m) in caps.iter().enumerate() {
                            t.set(i, m.map(|m| m.as_str().to_owned()))?;
                        }
                        for name in re.capture_names().flatten() {
                            t.set(name, caps.name(name).map(|m| m.as_str().to_owned()))?;
                        }
                        Ok(Value::Table(t))
                    }
                }
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        awb.set(
            "gsub",
            lua.create_function(|_, (text, re, rep, max): (String, String, String, Option<usize>)| {
                let re = regex(&re)?;
                let rep = normalize_replacement(&rep);
                let mut count = 0usize;
                let out = re
                    .try_replacen(&text, max.unwrap_or(0), |caps: &fancy_regex::Captures<'_, str>| {
                        count += 1;
                        let mut dst = String::new();
                        caps.expand(&rep, &mut dst);
                        dst
                    })
                    .map_err(mlua::Error::external)?;
                Ok((out.into_owned(), count))
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        let l = logs.clone();
        awb.set(
            "log",
            lua.create_function(move |_, msg: String| {
                let mut logs = l.borrow_mut();
                if logs.len() < 200 {
                    logs.push(msg.chars().take(500).collect());
                }
                Ok(())
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        globals.set("awb", awb).map_err(err)?;

        let page = lua.create_table().map_err(err)?;
        page.set("title", ctx.title.as_str()).map_err(err)?;
        page.set("namespace", ctx.namespace).map_err(err)?;
        page.set("categories", lua.create_sequence_from(ctx.categories.iter().map(String::as_str)).map_err(err)?)
            .map_err(err)?;
        page.set("templates", lua.create_sequence_from(ctx.templates.iter().map(String::as_str)).map_err(err)?)
            .map_err(err)?;
        page.set("username", ctx.username.as_deref()).map_err(err)?;
        globals.set("page", page).map_err(err)?;

        Ok(LuaEngine { lua, deadline, logs, plugins: Vec::new() })
    }

    fn arm(&self) {
        self.deadline.set(Instant::now() + CALL_BUDGET);
    }

    /// Messages written with `awb.log` so far.
    pub fn take_logs(&self) -> Vec<String> {
        std::mem::take(&mut self.logs.borrow_mut())
    }

    /// Evaluate a condition expression such as `page.namespace == 0 and #text > 500`.
    /// `text` is available as a global.
    pub fn condition(&self, expr: &str, text: &str) -> Result<bool, String> {
        self.arm();
        self.lua.globals().set("text", text).map_err(err)?;
        let value: Value = self.lua.load(format!("return ({expr})")).set_name("condition").eval().map_err(err)?;
        Ok(!matches!(value, Value::Nil | Value::Boolean(false)))
    }

    /// Load a plugin into its own environment (globals are readable, but its
    /// definitions don't leak into other plugins).
    pub fn load_plugin(&mut self, plugin: &Plugin) -> Result<(), String> {
        self.arm();
        let env: Table = self.lua.create_table().map_err(err)?;
        let meta = self.lua.create_table().map_err(err)?;
        meta.set("__index", self.lua.globals()).map_err(err)?;
        env.set_metatable(Some(meta)).map_err(err)?;
        self.lua
            .load(plugin.code.as_str())
            .set_name(plugin.name.as_str())
            .set_environment(env.clone())
            .exec()
            .map_err(err)?;
        let get = |name: &str| -> Option<Function> { env.raw_get::<Option<Function>>(name).ok().flatten() };
        self.plugins.push(LoadedPlugin { name: plugin.name.clone(), skip: get("skip"), transform: get("transform") });
        Ok(())
    }

    /// Ask each plugin whether to skip the page: `(plugin, reason)`.
    pub fn plugin_skip(&self, text: &str) -> Result<Option<(String, String)>, (String, String)> {
        let page: Table = self.lua.globals().get("page").map_err(|e| (String::new(), err(e)))?;
        for p in &self.plugins {
            if let Some(f) = &p.skip {
                self.arm();
                let reason: Option<String> = f.call((text, page.clone())).map_err(|e| (p.name.clone(), err(e)))?;
                if let Some(r) = reason.filter(|r| !r.trim().is_empty()) {
                    return Ok(Some((p.name.clone(), r)));
                }
            }
        }
        Ok(None)
    }

    /// Run every plugin's `transform`, in order: `(new text, plugins that changed it)`.
    pub fn plugin_transform(&self, text: &str) -> Result<(String, Vec<String>), (String, String)> {
        let page: Table = self.lua.globals().get("page").map_err(|e| (String::new(), err(e)))?;
        let mut current = text.to_owned();
        let mut changed_by = Vec::new();
        for p in &self.plugins {
            if let Some(f) = &p.transform {
                self.arm();
                let out: Option<String> =
                    f.call((current.as_str(), page.clone())).map_err(|e| (p.name.clone(), err(e)))?;
                if let Some(out) = out
                    && out != current
                {
                    current = out;
                    changed_by.push(p.name.clone());
                }
            }
        }
        Ok((current, changed_by))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> LuaEngine {
        let ctx = PageContext {
            title: "São Paulo".into(),
            namespace: 0,
            categories: vec!["Categoria:Cidades".into()],
            ..PageContext::default()
        };
        LuaEngine::new(&ctx).unwrap()
    }

    #[test]
    fn conditions_see_page_and_text() {
        let e = engine();
        assert!(e.condition("page.namespace == 0 and page.title:find('Paulo') ~= nil", "x").unwrap());
        assert!(!e.condition("#text > 5", "abc").unwrap());
        assert!(e.condition("page.categories[1] == 'Categoria:Cidades'", "").unwrap());
        assert!(e.condition("awb.find(text, [[\\bteh\\b]])", "a teh b").unwrap());
        assert!(e.condition("syntax error here", "").is_err());
    }

    #[test]
    fn sandbox_has_no_escape_hatches() {
        let e = engine();
        for expr in ["os", "io", "require", "load", "dofile", "debug", "package", "print"] {
            assert!(!e.condition(expr, "").unwrap(), "{expr} should be nil");
        }
    }

    #[test]
    fn runaway_scripts_are_stopped() {
        let e = engine();
        let start = Instant::now();
        let r = e.condition("(function() while true do end end)()", "");
        assert!(r.unwrap_err().contains("time limit"));
        assert!(start.elapsed() < Duration::from_secs(5));
        let r = e.condition("(function() local t = {} for i = 1, 1e9 do t[i] = ('x'):rep(1000) end end)()", "");
        assert!(r.is_err());
    }

    #[test]
    fn plugins_skip_and_transform_in_isolation() {
        let mut e = engine();
        e.load_plugin(&Plugin {
            name: "a".into(),
            enabled: true,
            code: r#"
                local n = 0
                function transform(text, page)
                    local out, c = awb.gsub(text, [[\bteh\b]], "the")
                    awb.log("fixed " .. c)
                    return out
                end"#
                .into(),
        })
        .unwrap();
        e.load_plugin(&Plugin {
            name: "b".into(),
            enabled: true,
            code: r#"function skip(text, page) if text:find("{{nobots}}", 1, true) then return "nobots" end end"#
                .into(),
        })
        .unwrap();
        assert_eq!(e.plugin_transform("teh cat").unwrap(), ("the cat".into(), vec!["a".into()]));
        assert_eq!(e.take_logs(), vec!["fixed 1"]);
        assert_eq!(e.plugin_skip("{{nobots}}").unwrap(), Some(("b".into(), "nobots".into())));
        assert_eq!(e.plugin_skip("ok").unwrap(), None);
        // Definitions stay in each plugin's environment.
        assert!(!e.condition("transform", "").unwrap());
    }

    #[test]
    fn match_returns_captures() {
        let e = engine();
        assert!(e.condition("awb.match('ano 1554', [[(?<ano>\\d{4})]]).ano == '1554'", "").unwrap());
    }
}
