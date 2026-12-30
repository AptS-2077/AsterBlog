//! Build a complete immutable publication. Requests only look up finished files.
use axum::body::Bytes;
use minijinja::{Environment, context};
use pulldown_cmark::{Event, Options, Parser, html};
use serde::Serialize;
use std::{collections::BTreeMap, fs, path::Path};

pub fn markdown(text: &str) -> String {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let events = Parser::new_ext(text, options).map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
        other => other,
    });
    let mut output = String::new();
    html::push_html(&mut output, events);
    ammonia::Builder::default()
        .url_schemes(["https", "http", "mailto"].into_iter().collect())
        .clean(&output)
        .to_string()
}

#[derive(Serialize)]
pub struct Article {
    pub id: String,
    pub title: String,
    pub author: String,
    pub date: String,
    #[serde(skip)]
    pub content: String,
}

pub struct Site(BTreeMap<String, Bytes>);

impl Site {
    pub fn build(site: &str, posts: Vec<Article>) -> anyhow::Result<Self> {
        let mut env = Environment::new();
        env.add_template("blog.html", include_str!("../theme/blog.html"))?;
        let template = env.get_template("blog.html")?;
        let mut files = BTreeMap::new();
        files.insert(
            "comments.js".into(),
            Bytes::from_static(include_bytes!("../theme/comments.js")),
        );
        files.insert(
            "blog.css".into(),
            Bytes::from_static(include_bytes!("../theme/blog.css")),
        );
        files.insert(
            "index.html".into(),
            template.render(context!(site, posts => &posts))?.into(),
        );
        for article in &posts {
            anyhow::ensure!(
                !article.id.is_empty() && article.id.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid post id"
            );
            let page =
                template.render(context!(site, article, body => markdown(&article.content)))?;
            files.insert(format!("posts/{}/index.html", article.id), page.into());
        }
        Ok(Self(files))
    }

    pub fn get(&self, path: &str) -> Option<Bytes> {
        self.0.get(path).cloned()
    }

    // Export into a fresh directory only. Never mix two releases.
    pub fn export(&self, path: &Path) -> anyhow::Result<()> {
        fs::create_dir(path)?;
        for (name, bytes) in &self.0 {
            let file = path.join(name);
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(file, bytes)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sanitizes_markdown_and_escapes_metadata() {
        let article = Article {
            id: "ab".into(),
            title: "<script>x</script>".into(),
            author: "<img>".into(),
            date: "today".into(),
            content: "**hello** [link](javascript:alert) <iframe src=x></iframe>".into(),
        };
        let site = Site::build("A&B", vec![article]).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("public");
        site.export(&out).unwrap();
        assert!(site.export(&out).is_err());
        let page = fs::read_to_string(out.join("posts/ab/index.html")).unwrap();
        assert!(page.contains("<strong>hello</strong>") && page.contains("A&amp;B"));
        // Only the theme's own comment loader is executable.
        let loader = r#"<script src="/comments.js" defer></script>"#;
        assert_eq!(page.matches(loader).count(), 1);
        let page = page.replacen(loader, "", 1);
        for tag in ["<script", "<img", "<iframe", "javascript:"] {
            assert!(!page.contains(tag), "{tag}");
        }
    }
    #[test]
    fn rejects_path_components_in_exports() {
        let post = Article {
            id: "../data".into(),
            title: String::new(),
            author: String::new(),
            date: String::new(),
            content: String::new(),
        };
        assert!(Site::build("Test", vec![post]).is_err());
    }
}
