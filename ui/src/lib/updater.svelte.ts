// Automatic updates through the Tauri updater (signed GitHub releases).
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { errorMessage } from "./api";

type Status = "idle" | "checking" | "available" | "none" | "downloading" | "installed" | "error";

class Updater {
  status = $state<Status>("idle");
  version = $state<string | null>(null);
  notes = $state("");
  progress = $state(0);
  error = $state<string | null>(null);
  dismissed = $state(false);
  private update: Update | null = null;

  async check(silent = true) {
    this.status = "checking";
    this.error = null;
    try {
      const u = await check();
      if (u) {
        this.update = u;
        this.version = u.version;
        this.notes = u.body ?? "";
        this.status = "available";
        this.dismissed = false;
      } else {
        this.status = "none";
      }
    } catch (e) {
      // No published updates yet, offline, or not running inside the app.
      this.status = silent ? "idle" : "error";
      this.error = silent ? null : errorMessage(e);
    }
  }

  async install() {
    if (!this.update) return;
    this.status = "downloading";
    this.progress = 0;
    let total = 0;
    let done = 0;
    try {
      await this.update.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        if (ev.event === "Progress") {
          done += ev.data.chunkLength;
          this.progress = total ? done / total : 0;
        }
      });
      this.status = "installed";
      await relaunch();
    } catch (e) {
      this.status = "error";
      this.error = errorMessage(e);
    }
  }
}

export const updater = new Updater();
