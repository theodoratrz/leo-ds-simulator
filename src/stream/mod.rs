use crate::dag::{Event, Hash};

pub struct GlobalStream{
    stream: Vec<Event>
}

pub struct LocalStream{
    stream: Vec<Event>
}

impl GlobalStream {
    pub fn new() -> Self {
        GlobalStream { stream: Vec::new() }
    }

    pub fn push(&mut self, event: Event) {
        self.stream.push(event);
    }

    pub fn get_events(&self) -> &Vec<Event> {
        &self.stream
    }
}

impl LocalStream {
    pub fn new() -> Self {
        LocalStream { stream: Vec::new() }
    }

    pub fn push(&mut self, event: Event) {
        self.stream.push(event);
    }

    pub fn get_events(&self) -> &Vec<Event> {
        &self.stream
    }
}