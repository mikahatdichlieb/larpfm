/// State of the stations screen: a list, or an add/edit form on top of it.
#[derive(Default)]
pub struct Editor {
    pub sel: usize,
    pub form: Option<Form>,
}

pub struct Form {
    pub idx: Option<usize>, // None = adding
    pub name: String,
    pub url: String,
    pub field: usize, // 0 = name, 1 = url
    pub err: Option<String>,
}

impl Form {
    pub fn new(idx: Option<usize>, name: &str, url: &str) -> Form {
        Form {
            idx,
            name: name.into(),
            url: url.into(),
            field: 0,
            err: None,
        }
    }

    pub fn text(&mut self) -> &mut String {
        if self.field == 0 {
            &mut self.name
        } else {
            &mut self.url
        }
    }
}
