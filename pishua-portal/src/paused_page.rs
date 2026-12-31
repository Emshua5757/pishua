use askama::Template;

use crate::language::Words;

#[derive(Template)]
#[template(path = "paused.html")]
pub struct PausedPage {
    pub short_name: String,
    pub time: String,
    pub words: Words,
}
