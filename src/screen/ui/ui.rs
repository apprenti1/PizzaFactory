#![allow(dead_code)]
use iced::{widget::text, Element, Task};

pub fn run() -> iced::Result {
    iced::application("Pizza Factory", App::update, App::view).run()
}

#[derive(Default)]
struct App;

#[derive(Debug, Clone)]
enum Message {}

impl App {
    fn update(&mut self, _msg: Message) -> Task<Message> {
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        text("Pizza Factory GUI — TODO").into()
    }
}
