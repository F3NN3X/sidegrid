//! The files of a new package: small, valid, and each a place to start from.
use super::Kind;

/// What the guide for whoever writes this kind of package says: made from the schemas, so it can't fall behind them.
pub(super) fn guide(kind: Kind) -> &'static str {
    match kind {
        Kind::Plugin => include_str!("../generated/guides/plugin.md"),
        Kind::Widget => include_str!("../generated/guides/widget.md"),
        Kind::Theme => include_str!("../generated/guides/theme.md"),
        Kind::Screen => include_str!("../generated/guides/screen.md"),
    }
}

/// `publisher.name` as a title: the name's words, with a capital.
fn title(id: &str) -> String {
    let name = id.split_once('.').map_or(id, |(_, name)| name);
    let mut words = name.split('-').filter(|w| !w.is_empty());
    let first = words.next().unwrap_or(name);
    let mut text: String = first
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .chain(first.chars().skip(1))
        .collect();
    for word in words {
        text.push(' ');
        text.push_str(word);
    }
    text
}

/// Every file of a new package, by its place in the folder.
pub(super) fn files(kind: Kind, id: &str) -> Vec<(String, String)> {
    let (publisher, name) = id.split_once('.').unwrap_or(("", id));
    let title = title(id);
    let about = match kind {
        Kind::Plugin => "Brings values from a service of its own.",
        Kind::Widget => "One widget.",
        Kind::Theme => "One theme.",
        Kind::Screen => "One screen.",
    };
    let manifest = format!(
        "{{\n  \"format\": 1,\n  \"title\": {title:?},\n  \"about\": {about:?},\n  \"version\": \"0.1.0\",\n  \"author\": {publisher:?},\n  \"license\": \"MIT\"\n}}\n"
    );
    let readme = format!(
        "# {title}\n\n{about}\n\nThe package is `{id}`. Check it with `sidegrid check .` and pack it with `sidegrid pack .`: that writes `{id}-0.1.0.sidegrid`, which can be shared.\n\nWrite what it is for, and how to use it, here.\n"
    );
    let own = |path: &str, text: String| (path.to_string(), text);
    let mut all = vec![
        own("sidegrid.json", manifest),
        own("README.md", readme),
        own("AGENTS.md", guide(kind).to_string()),
    ];
    match kind {
        Kind::Plugin => {
            all.push(own("plugin/plugin.json", PLUGIN.to_string()));
            all.push(own("plugin/plugin.js", PLUGIN_JS.to_string()));
            all.push(own("dev/answer.json", ANSWER.to_string()));
        }
        Kind::Widget => all.push(own(&format!("widgets/{name}/widget.json"), widget(&title))),
        Kind::Theme => all.push(own(&format!("themes/{name}/theme.json"), theme(&title))),
        Kind::Screen => all.push(own(&format!("screens/{name}/screen.json"), screen(&title))),
    }
    all
}

fn widget(title: &str) -> String {
    format!(
        r#"{{
  "format": 1,
  "title": {title:?},
  "about": "Shows one value.",
  "icon": "cpu",
  "settings": [
    {{ "type": "value", "id": "value", "title": "Value", "default": "cpu.load" }}
  ],
  "view": {{
    "col": [
      {{ "text": "{{set.value:label}}", "style": "label" }},
      {{ "number": "{{set.value}}", "size": "XXL", "grow": 1 }}
    ]
  }}
}}
"#
    )
}

fn theme(title: &str) -> String {
    format!(
        r##"{{
  "format": 1,
  "title": {title:?},
  "colors": {{
    "screen": "#101418",
    "card": "#1a2027",
    "text": "#f1f4f7",
    "accent": "#4fb3a5"
  }},
  "background": {{ "fill": "screen" }}
}}
"##
    )
}

fn screen(title: &str) -> String {
    format!(
        r#"{{
  "format": 1,
  "title": {title:?},
  "size": {{ "width": 1920, "height": 480 }},
  "grid": {{ "columns": 12, "rows": 6, "gap": 8, "pad": 8 }},
  "theme": "sidegrid/classic",
  "pages": [
    {{
      "id": "main",
      "title": "Main",
      "icon": "home",
      "cards": [
        {{ "id": "glance", "widget": "sidegrid/glance", "at": [0, 0, 12, 6] }}
      ]
    }}
  ]
}}
"#
    )
}

const PLUGIN: &str = r#"{
  "format": 1,
  "connections": [
    {
      "id": "main",
      "title": "My service",
      "about": "The service this plugin reads.",
      "address": "yours",
      "example": "https://service.example",
      "auth": { "bearer": "key" },
      "fields": [{ "type": "secret", "id": "key", "title": "Token" }]
    }
  ],
  "asks": {
    "status": { "every": 30, "connection": "main", "get": { "status": "api/status" } }
  },
  "values": {
    "online": { "label": "Online", "type": "bool" },
    "load": { "label": "Load", "unit": "%", "min": 0, "max": 100 }
  }
}
"#;

const PLUGIN_JS: &str = "// Turns what the service says into values. The app signs in and asks; this only reads the answers.
export async function status({ status }) {
  return { online: Boolean(status.up), load: status.load };
}
";

const ANSWER: &str = r#"{
  "connection": "main",
  "answers": { "api/status": { "up": true, "load": 12 } }
}
"#;
