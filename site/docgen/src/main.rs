//! Turns `docs/*.md` into the website's documentation pages.
//!
//! Usage: `annita-docgen <docs dir> <output dir> [repository URL]`
//!
//! - `docs/README.md` becomes `<out>/index.html`; every other `name.md`
//!   becomes `<out>/name/index.html`, served at `/docs/name/`.
//! - `docs/diagrams/*` is copied to `<out>/diagrams/`.
//! - Links between docs (`profiles.md#format`) become site links.
//! - Links to source files (`../core/src/pump.rs`) point at the repository
//!   when a URL is given; without one they become plain text.
//!
//! The docs stay plain Markdown that also reads well on GitHub.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use pulldown_cmark::{html, CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Sidebar order. Docs not listed here are still built, after these.
const ORDER: &[&str] = &[
    "README",
    "disclaimer",
    "architecture",
    "hardware",
    "bill-of-materials",
    "pump-control",
    "profiles",
    "ble-protocol",
    "simulator",
    "development",
];

const TEMPLATE: &str = include_str!("../template.html");

struct Doc {
    slug: String,
    title: String,
    markdown: String,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: annita-docgen <docs dir> <output dir> [repository URL]");
        std::process::exit(2);
    }
    let docs_dir = PathBuf::from(&args[1]);
    let out_dir = PathBuf::from(&args[2]);
    let repo = args.get(3).map(|s| s.trim_end_matches('/').to_string()).filter(|s| !s.is_empty());

    if let Err(e) = run(&docs_dir, &out_dir, repo.as_deref()) {
        eprintln!("docgen: {e}");
        std::process::exit(1);
    }
}

fn run(docs_dir: &Path, out_dir: &Path, repo: Option<&str>) -> Result<(), String> {
    let mut docs = Vec::new();
    for entry in fs::read_dir(docs_dir).map_err(|e| format!("{}: {e}", docs_dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let markdown = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let title = first_heading(&markdown).unwrap_or_else(|| stem.clone());
        docs.push(Doc { slug: stem, title, markdown });
    }
    let rank = |slug: &str| ORDER.iter().position(|s| *s == slug).unwrap_or(ORDER.len());
    docs.sort_by(|a, b| rank(&a.slug).cmp(&rank(&b.slug)).then(a.slug.cmp(&b.slug)));
    if docs.is_empty() {
        return Err(format!("no .md files in {}", docs_dir.display()));
    }

    if out_dir.exists() {
        fs::remove_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    }
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    copy_dir(&docs_dir.join("diagrams"), &out_dir.join("diagrams"))?;

    let known: HashMap<String, String> = docs.iter().map(|d| (d.slug.clone(), d.title.clone())).collect();
    let mut problems = Vec::new();
    for doc in &docs {
        let body = render(&doc.markdown, &known, repo, &mut problems, &doc.slug);
        let nav = sidebar(&docs, &doc.slug);
        let page = TEMPLATE
            .replace("{{title}}", &escape(&doc.title))
            .replace("{{nav}}", &nav)
            .replace("{{body}}", &body)
            .replace("{{source}}", &source_link(repo, &doc.slug));
        let dir = if doc.slug == "README" { out_dir.to_path_buf() } else { out_dir.join(&doc.slug) };
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("index.html"), page).map_err(|e| e.to_string())?;
        println!("  /docs/{}", if doc.slug == "README" { String::new() } else { format!("{}/", doc.slug) });
    }
    if !problems.is_empty() {
        return Err(format!("broken links:\n  {}", problems.join("\n  ")));
    }
    Ok(())
}

fn first_heading(markdown: &str) -> Option<String> {
    markdown.lines().find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
}

fn page_url(slug: &str) -> String {
    if slug == "README" {
        "/docs/".to_string()
    } else {
        format!("/docs/{slug}/")
    }
}

fn sidebar(docs: &[Doc], current: &str) -> String {
    let mut s = String::from("<ul>");
    for d in docs {
        let label = if d.slug == "README" { "Overview" } else { d.title.as_str() };
        let class = if d.slug == current { " class=\"current\"" } else { "" };
        let icon = if d.slug == "README" { "overview" } else { d.slug.as_str() };
        s.push_str(&format!(
            "<li><a{class} href=\"{}\"><img src=\"/assets/icons/{icon}.svg\" alt=\"\">{}</a></li>",
            page_url(&d.slug),
            escape(label)
        ));
    }
    s.push_str("</ul>");
    s
}

fn source_link(repo: Option<&str>, slug: &str) -> String {
    match repo {
        Some(repo) => format!(
            "<a href=\"{repo}/blob/main/docs/{slug}.md\" rel=\"noopener\">View this page's source</a>"
        ),
        None => String::new(),
    }
}

/// Markdown to HTML: heading ids, rewritten links, and an "on this page" list.
fn render(
    markdown: &str,
    known: &HashMap<String, String>,
    repo: Option<&str>,
    problems: &mut Vec<String>,
    page: &str,
) -> String {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let mut events: Vec<Event> = Parser::new_ext(markdown, options).collect();

    // Heading ids, GitHub style, so `page.md#section` links work on both.
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut toc = Vec::new();
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Heading { level, .. }) = &events[i] {
            let level = *level;
            let mut text = String::new();
            let mut j = i + 1;
            while j < events.len() && !matches!(events[j], Event::End(TagEnd::Heading(_))) {
                if let Event::Text(t) | Event::Code(t) = &events[j] {
                    text.push_str(t);
                }
                j += 1;
            }
            let mut id = slugify(&text);
            let n = used.entry(id.clone()).or_insert(0);
            if *n > 0 {
                id = format!("{id}-{n}");
            }
            *n += 1;
            if level == HeadingLevel::H2 {
                toc.push((id.clone(), text.clone()));
            }
            if let Event::Start(Tag::Heading { id: slot, .. }) = &mut events[i] {
                *slot = Some(CowStr::from(id));
            }
            i = j;
        }
        i += 1;
    }

    // Links and images.
    let mut dropped_links: Vec<bool> = Vec::new();
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    for event in events {
        match event {
            Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
                match rewrite_link(&dest_url, known, repo) {
                    Link::Url(url) => {
                        dropped_links.push(false);
                        out.push(Event::Start(Tag::Link { link_type, dest_url: url.into(), title, id }));
                    }
                    Link::Drop => dropped_links.push(true),
                    Link::Broken => {
                        problems.push(format!("{page}.md → {dest_url}"));
                        dropped_links.push(true);
                    }
                }
            }
            Event::End(TagEnd::Link) => {
                if !dropped_links.pop().unwrap_or(false) {
                    out.push(Event::End(TagEnd::Link));
                }
            }
            Event::Start(Tag::Image { link_type, dest_url, title, id }) => {
                let url = if is_external(&dest_url) {
                    dest_url.to_string()
                } else {
                    format!("/docs/{}", dest_url.trim_start_matches("./"))
                };
                out.push(Event::Start(Tag::Image { link_type, dest_url: url.into(), title, id }));
            }
            other => out.push(other),
        }
    }

    let mut body = String::new();
    html::push_html(&mut body, out.into_iter());
    // Wide tables scroll inside the page instead of widening it.
    let body = body.replace("<table>", "<div class=\"table-wrap\"><table>").replace("</table>", "</table></div>");
    // Diagrams load as they scroll into view.
    let body = body.replace("<img src=\"/docs/diagrams/", "<img loading=\"lazy\" src=\"/docs/diagrams/");

    if toc.len() >= 3 {
        let mut list = String::from("<nav class=\"toc\"><p>On this page</p><ul>");
        for (id, text) in &toc {
            list.push_str(&format!("<li><a href=\"#{id}\">{}</a></li>", escape(text)));
        }
        list.push_str("</ul></nav>");
        // After the page title.
        match body.find("</h1>") {
            Some(at) => format!("{}{}{}", &body[..at + 5], list, &body[at + 5..]),
            None => format!("{list}{body}"),
        }
    } else {
        body
    }
}

enum Link {
    Url(String),
    /// A link to a source file with no repository URL: keep the text only.
    Drop,
    Broken,
}

fn is_external(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")
}

fn rewrite_link(url: &str, known: &HashMap<String, String>, repo: Option<&str>) -> Link {
    if is_external(url) || url.starts_with('#') {
        return Link::Url(url.to_string());
    }
    let (path, fragment) = match url.split_once('#') {
        Some((p, f)) => (p, format!("#{f}")),
        None => (url, String::new()),
    };
    if let Some(stem) = path.strip_suffix(".md").filter(|s| !s.contains('/')) {
        return if known.contains_key(stem) {
            Link::Url(format!("{}{fragment}", page_url(stem)))
        } else {
            Link::Broken
        };
    }
    if let Some(rest) = path.strip_prefix("../") {
        return match repo {
            Some(repo) => {
                let kind = if Path::new(rest).extension().is_some() { "blob" } else { "tree" };
                Link::Url(format!("{repo}/{kind}/main/{}{fragment}", rest.trim_end_matches('/')))
            }
            None => Link::Drop,
        };
    }
    if path.starts_with("diagrams/") {
        return Link::Url(format!("/docs/{path}"));
    }
    Link::Broken
}

/// GitHub's heading anchors: lowercase, spaces to hyphens, punctuation dropped.
fn slugify(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    if !from.exists() {
        return Ok(());
    }
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_file() {
            fs::copy(&path, to.join(path.file_name().unwrap_or_default())).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> HashMap<String, String> {
        [("README", "Docs"), ("profiles", "Profiles")]
            .into_iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn slugs_match_github() {
        assert_eq!(slugify("Starting and stopping a shot (`shot_control`)"), "starting-and-stopping-a-shot-shot_control");
        assert_eq!(slugify("The hardware boundary: MachineIo"), "the-hardware-boundary-machineio");
    }

    #[test]
    fn doc_links_become_site_links() {
        let url = |u| match rewrite_link(u, &known(), None) {
            Link::Url(u) => u,
            Link::Drop => "drop".into(),
            Link::Broken => "broken".into(),
        };
        assert_eq!(url("profiles.md#format"), "/docs/profiles/#format");
        assert_eq!(url("README.md"), "/docs/");
        assert_eq!(url("missing.md"), "broken");
        assert_eq!(url("../core/src/pump.rs"), "drop");
        assert_eq!(url("https://example.org/"), "https://example.org/");
    }

    #[test]
    fn source_links_point_at_the_repository() {
        let url = |u| match rewrite_link(u, &known(), Some("https://github.com/o/r")) {
            Link::Url(u) => u,
            _ => "other".into(),
        };
        assert_eq!(url("../core/src/pump.rs"), "https://github.com/o/r/blob/main/core/src/pump.rs");
        assert_eq!(url("../simulator/wasm"), "https://github.com/o/r/tree/main/simulator/wasm");
    }

    #[test]
    fn dropped_links_keep_their_text() {
        let mut problems = Vec::new();
        let html = render("See [`pump.rs`](../core/src/pump.rs).", &known(), None, &mut problems, "x");
        assert!(html.contains("<code>pump.rs</code>"));
        assert!(!html.contains("<a"));
        assert!(problems.is_empty());
    }
}
