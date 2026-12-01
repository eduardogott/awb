//! Read-only smoke test against a live wiki:
//! `cargo run -p awb-core --example smoke -- test.wikipedia.org "Main Page"`
use awb_core::api::{ClientConfig, MwClient};
use awb_core::pagelist::PageListSource;

#[tokio::main(flavor = "current_thread")]
async fn main() -> awb_core::Result<()> {
    let mut args = std::env::args().skip(1);
    let wiki = args.next().unwrap_or_else(|| "test.wikipedia.org".into());
    let title = args.next().unwrap_or_else(|| "Main Page".into());

    let client = MwClient::new(ClientConfig::new(&wiki)?)?;
    let site = client.site_info().await?;
    println!("{} ({}), {} namespaces", site.site_name, site.generator, site.namespaces.len());

    let page = client.fetch_page(&title).await?;
    println!("{}: exists={} rev={:?} {} bytes", page.title, page.exists, page.revision_id, page.content.len());

    let links = client.build_list(&PageListSource::LinksOn { title: title.clone() }, 5).await?;
    println!("links on {title}: {links:?}");
    let search = client.build_list(&PageListSource::Search { query: "wiki".into(), namespaces: vec![] }, 3).await?;
    println!("search: {search:?}");
    Ok(())
}
