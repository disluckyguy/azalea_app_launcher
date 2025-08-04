use std::{collections::HashMap, process};

use freedesktop_file_parser::DesktopAction;
use libazalea::{
    applet::{AppletEvent, AppletMessage, AppletRequest, Direction, connection},
    reexports::{
        iced::{
            self, Alignment, Background, Border, Color, Element, Length, Rectangle, Shadow, Size,
            Subscription, Task as Command, alignment,
            border::Radius,
            event,
            theme::{self, Palette},
            widget::{
                self, Container, MouseArea, Space, Text, button, column, container, image, row,
                stack, svg,
            },
            window::{self, Id},
        },
        iced_core::layout::Limits,
        iced_layershell::{
            self, MultiApplication,
            actions::{ActionCallback, IcedNewPopupSettings},
            reexport::{Anchor, Layer, NewLayerShellSettings},
            to_layer_message,
        },
        runtime::{Action, task, window::Action as WindowAction},
    },
    widget::{
        autosize::SizeBox,
        menu,
    },
};

use smithay_client_toolkit::reexports::calloop;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    app_data::{AppData, get_icon_path},
    utils::{limits_from_grid, size_from_direction},
    window::{
        WaylandMessage,
        wayland::{
            self,
            wlr_foreign_toplevel::{ToplevelEvent, ToplevelRequest},
        },
    },
};
#[derive(Debug)]
pub struct AppLauncher {
    apps: Vec<AppData>,
    applet_id: window::Id,
    direction: Direction,
    limits: Limits,
    intrinsic_size: Option<Size>,
    applet_size: Option<Size>,
    ids: HashMap<iced::window::Id, WindowInfo>,
    wayland_sender: Option<calloop::channel::Sender<wayland::Request>>,
    sender: Option<UnboundedSender<AppletRequest>>,
    focus_history: Vec<usize>,
    visible: bool,
    panel_size: u32,
    margin: (i32, i32, i32, i32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum WindowInfo {
    AppPopup(AppData),
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    OpenPopup(Rectangle<f32>, WindowInfo),
    OpenPopupAt(widget::container::Id, WindowInfo),
    Close(Id),
    AppTilePressed(AppData),
    Applet(AppletMessage),
    SizedLayout(Rectangle),
    Wayland(WaylandMessage),
    IcedEvent(iced::Event),
    RunAction(DesktopAction),
}

impl MultiApplication for AppLauncher {
    type Executor = iced::executor::Default;

    type Message = Message;

    type Theme = iced::Theme;

    type Flags = ();

    fn new(_flags: Self::Flags) -> (Self, Command<Self::Message>) {
        let applet_id = iced::window::Id::unique();
        let config = crate::config::Config::load().unwrap_or_default();
        let apps = config.pinned_apps();
        (
            Self {
                apps,
                direction: Direction::Bottom,
                applet_id,
                ids: HashMap::new(),
                limits: Limits::NONE.min_height(1.).min_width(1.),
                intrinsic_size: None,
                applet_size: None,
                wayland_sender: None,
                sender: None,
                focus_history: Vec::new(),
                visible: true,
                panel_size: 50,
                margin: Default::default(),
            },
            Command::done(Message::NewLayerShell {
                settings: NewLayerShellSettings {
                    size: Some((0, 50)),
                    layer: Layer::Top,
                    anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
                    exclusive_zone: Some(-1),
                    ..Default::default()
                },
                id: applet_id,
            }),
        )
    }

    fn namespace(&self) -> String {
        String::from("AppLauncher - Iced")
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        Subscription::batch(vec![
            Subscription::run(connection::applet_sub).map(Message::Applet),
            Subscription::run(crate::window::subscribe).map(Message::Wayland),
            event::listen().map(Message::IcedEvent),
        ])
    }

    fn theme(&self) -> Self::Theme {
        theme()
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Close(id) => {
                self.ids.remove(&id);
                task::effect(Action::Window(WindowAction::Close(id)))
            }
            Message::OpenPopup(rect, info) => {
                let mut tasks = vec![];

                println!("rect: {:?}", rect);

                let rect_center = rect.x + (rect.width / 2.0);
                let popup_size = (200, 200);

                let popup_pos = match self.direction {
                    Direction::Left => (self.panel_size as i32 + 6, rect.y as i32),
                    Direction::Right => (-(6 + popup_size.0 as i32), rect.y as i32),
                    Direction::Top => (
                        rect_center as i32 - (popup_size.0 / 2) as i32,
                        6 + self.panel_size as i32,
                    ),
                    Direction::Bottom => (
                        rect_center as i32 - (popup_size.0 / 2) as i32,
                        -(6 + popup_size.1 as i32),
                    ),
                };

                let id = iced::window::Id::unique();

                self.ids.insert(id.clone(), info);
                tasks.push(Command::done(Message::NewPopUp {
                    settings: IcedNewPopupSettings {
                        size: popup_size,
                        position: popup_pos,
                    },
                    id,
                }));

                Command::batch(tasks)
            }
            Message::OpenPopupAt(id, info) => {
                println!("opening popup for {:?}", id);
                Command::batch(
                    self.ids
                        .iter()
                        .map(|(id, _)| Command::done(Message::Close(*id)))
                        .collect::<Vec<Command<Message>>>(),
                )
                .chain(widget::container::visible_bounds(id.clone()).map(
                    move |r| {
                        if let Some(rect) = r {
                            Message::OpenPopup(rect, info.clone())
                        } else {
                            Message::OpenPopupAt(id.clone(), info.clone())
                        }
                    },
                ))
            }
            Message::Applet(event) => {
                println!("event: {event:?}");
                match event {
                    AppletMessage::Ready(sender) => {
                        sender.send(AppletRequest::Limits(self.limits)).unwrap();
                        self.sender = Some(sender);
                        Command::none()
                    }
                    AppletMessage::Event(applet_event) => {
                        println!("event {applet_event:?}");
                        match applet_event {
                            AppletEvent::Size(width, height) => {
                                self.applet_size = Some(Size::new(width as f32, height as f32));
                                Command::done(Message::SetInputRegion {
                                    id: self.applet_id,
                                    callback: ActionCallback::new(move |region| {
                                        region.add(0, 0, width as i32, height as i32);
                                    }),
                                })
                            }
                            AppletEvent::Margin {
                                top,
                                right,
                                bottom,
                                left,
                            } => {
                                self.margin = (top, right, bottom, left);
                                Command::done(Message::MarginChange {
                                    id: self.applet_id,
                                    margin: (top, right, bottom, left),
                                })
                            }
                            AppletEvent::Direction(direction) => {
                                self.direction = direction.clone();
                                let size = size_from_direction(&direction, self.panel_size);
                                Command::done(Message::AnchorSizeChange {
                                    id: self.applet_id,
                                    anchor: direction.into(),
                                    size,
                                })
                            }
                            AppletEvent::PanelSize(size) => {
                                self.panel_size = size;
                                Command::done(Message::SizeChange {
                                    id: self.applet_id,
                                    size: size_from_direction(&self.direction, size),
                                })
                            }
                            AppletEvent::Show => {
                                self.visible = true;
                                Command::none()
                            }
                            AppletEvent::Hide => {
                                self.visible = false;
                                Command::none()
                            }
                        }
                    }
                }
            }
            Message::SizedLayout(bounds) => {
                if Some(bounds.size()) != self.intrinsic_size {
                    println!("sending");
                    self.intrinsic_size = Some(bounds.size());
                    if let Some(sender) = &self.sender {
                        sender
                            .send(AppletRequest::Intrinsic(bounds.size()))
                            .unwrap();
                        self.intrinsic_size = Some(bounds.size())
                    }
                }
                Command::none()
            }
            Message::RunAction(action) => {
                let exec = action.exec.clone();
                if let Some(exec) = exec {
                    let exec = exec.clone().replace("%F", "").replace("%U", "");
                    let exec_split: Vec<&str> = exec.trim().split(" ").collect();
                    let program = exec_split.get(0);
                    let args = exec_split.get(1..exec_split.len());
                    if let Some(program) = program {
                        _ = process::Command::new(program)
                            .current_dir(dirs::home_dir().unwrap())
                            .args(args.unwrap_or_default())
                            .spawn();
                    }
                }
                Command::none()
            }
            Message::AppTilePressed(app) => {
                if !app.windows.is_empty() {
                    let Some(sender) = self.wayland_sender.clone() else {
                        return Command::none();
                    };
                    if !app
                        .windows
                        .iter()
                        .any(|i| Some(&i.id) == self.focus_history.last())
                    {
                        let id = self
                            .focus_history
                            .iter()
                            .rev()
                            .find(|i| app.windows.iter().any(|ti| ti.id == **i))
                            .copied()
                            .unwrap_or(app.windows.last().unwrap().id);
                        self.focus_history.retain(|i| *i != id);
                        self.focus_history.push(id);
                        sender
                            .send(wayland::Request::Toplevel(ToplevelRequest::WindowFocus(id)))
                            .unwrap();
                        return Command::none();
                    }
                    if app.windows.len() == 1 {
                        let info = app.windows.first().unwrap();
                        if info.focused {
                            sender
                                .send(if info.minimized {
                                    wayland::Request::Toplevel(ToplevelRequest::WindowUnminimize(
                                        info.id,
                                    ))
                                } else {
                                    wayland::Request::Toplevel(ToplevelRequest::WindowMinimize(
                                        info.id,
                                    ))
                                })
                                .unwrap();
                        } else {
                            sender
                                .send(wayland::Request::Toplevel(ToplevelRequest::WindowFocus(
                                    info.id,
                                )))
                                .unwrap();
                        }
                        return Command::none();
                    } else {
                        let focused_index = app
                            .windows
                            .iter()
                            .position(|info| info.id == self.focus_history.last().copied().unwrap())
                            .unwrap();
                        println!(
                            "{:?} {:?}",
                            focused_index,
                            app.windows.iter().map(|w| w.id).collect::<Vec<_>>()
                        );
                        println!("{:?}", self.focus_history);
                        let focused_app = app
                            .windows
                            .get(focused_index + 1)
                            .unwrap_or(app.windows.first().unwrap());
                        println!("{:?}", focused_app.id);
                        self.focus_history.retain(|i| *i != focused_app.id);
                        self.focus_history.push(focused_app.id);
                        sender
                            .send(wayland::Request::Toplevel(ToplevelRequest::WindowFocus(
                                focused_app.id,
                            )))
                            .unwrap();
                    }
                } else {
                    _ = app.launch();
                }

                Command::none()
            }
            Message::Wayland(message) => {
                match message {
                    WaylandMessage::Ready(sender) => {
                        self.wayland_sender = Some(sender);
                        Command::none()
                    }
                    WaylandMessage::Event(wayland::Event::Toplevel(event)) => match event {
                        ToplevelEvent::NewToplevel(_data) => Command::none(),
                        ToplevelEvent::ToplevelDone(data) => {
                            let info = data.info().expect("Info not present");
                            match self.apps.iter_mut().find(|app| {
                                app.id.to_lowercase() == info.app_id.clone().to_lowercase()
                            }) {
                                Some(app) => {
                                    app.windows.push(info.clone());
                                }
                                None => {
                                    let Some(mut app) =
                                        AppData::from_app_id(info.app_id.clone().to_lowercase())
                                    else {
                                        return Command::none();
                                    };
                                    app.windows.push(info.clone());
                                    self.apps.push(app);
                                }
                            };
                            if info.focused {
                                self.focus_history.retain(|i| i != &info.id);
                                self.focus_history.push(info.id);
                            }
                            Command::none()
                        }
                        ToplevelEvent::ToplevelUpdate(data) => {
                            let info = data.info().expect("info not present");
                            match self.apps.iter_mut().find(|app| {
                                app.id.to_lowercase() == info.app_id.clone().to_lowercase()
                            }) {
                                Some(app) => {
                                    let window =
                                        app.windows.iter_mut().find(|w| w.id == info.id).unwrap();
                                    window.id = info.id;
                                    window.app_id = info.app_id.to_lowercase();
                                    window.focused = info.focused;
                                    window.fullscreen = info.fullscreen;
                                    window.minimized = info.minimized;
                                    window.maximized = info.maximized;

                                    if window.focused {
                                        self.focus_history.retain(|i| *i != window.id);
                                        self.focus_history.push(window.id);
                                    }
                                }
                                None => {}
                            };

                            Command::none()
                        }
                        ToplevelEvent::ToplevelClose(data) => {
                            let info = data.info().expect("Info not present");
                            match self.apps.iter_mut().enumerate().find(|(_, app)| {
                                app.id.to_lowercase() == info.app_id.clone().to_lowercase()
                            }) {
                                Some((index, app)) => {
                                    let window_index =
                                        app.windows.iter().position(|w| w.id == info.id).unwrap();
                                    app.windows.remove(window_index);
                                    if app.windows.is_empty() && !app.pinned {
                                        self.apps.remove(index);
                                    }
                                }
                                None => {}
                            };
                            Command::none()
                        }
                    },
                    _ => Command::none(),
                }
            }
            Message::IcedEvent(event) => match event {
                iced::Event::Window(window::Event::Unfocused | window::Event::Resized(_)) => {
                    Command::batch(
                        self.ids
                            .iter()
                            .map(|(id, _)| Command::done(Message::Close(*id)))
                            .collect::<Vec<Command<Message>>>(),
                    )
                }
                _ => Command::none(),
            },
            _ => Command::none(),
        }
    }

    fn view(&self, id: iced::window::Id) -> Element<Message> {
        if let Some(info) = self.id_info(id) {
            return container(match info {
                WindowInfo::AppPopup(app_data) => {
                    let mut menu = Vec::new();

                    for (name, action) in app_data.desktop.actions {
                        menu.push(
                            menu::MenuItem::new(Text::new(name).into())
                                .on_press(Message::RunAction(action)),
                        )
                    }

                    Container::new(column![
                        menu::Section::from_vec(menu).title("Actions".into())
                    ])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|theme| iced::widget::container::Style {
                        text_color: Some(theme.palette().text),
                        background: Some(Background::Color(theme.palette().background)),
                        border: Border::default().rounded(8),
                        ..Default::default()
                    })
                }
            })
            .style(|theme| container::Style {
                text_color: Some(theme.palette().text),
                background: Some(Background::Color(theme.palette().background)),
                border: Border::default().rounded(8),
                ..Default::default()
            })
            .into();
        }
        let app_list: Vec<Element<Message>> = self
            .apps
            .iter()
            .map(|a| app_tile(a, self.panel_size).into())
            .collect();
        let dynamic_apps_list: Element<'_, Message> = match self.direction {
            Direction::Top | Direction::Bottom => row(app_list).into(),
            Direction::Left | Direction::Right => column(app_list).into(),
        };

        let mut size_box = SizeBox::new(
            container(dynamic_apps_list)
                .height(Length::Shrink)
                .width(Length::Shrink),
        )
        .width(Length::Shrink)
        .height(Length::Shrink)
        .limits(limits_from_grid(&self.limits, self.panel_size))
        .on_layout(|bounds| {
            if self.intrinsic_size != Some(bounds.size()) {
                Some(Message::SizedLayout(bounds))
            } else {
                None
            }
        });

        if self.visible {
            if let Some(size) = self.applet_size {
                size_box = size_box
                    .width(size.width)
                    .height(size.height)
                    .max_width(size.width)
                    .max_height(size.height);
            };
        } else {
            size_box = size_box.width(0).height(0);
        }

        size_box.into()
    }

    fn style(&self, theme: &iced::Theme) -> iced_layershell::Appearance {
        iced_layershell::Appearance {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        }
    }
}

impl AppLauncher {
    fn id_info(&self, id: iced::window::Id) -> Option<WindowInfo> {
        self.ids.get(&id).cloned()
    }
}

fn app_tile<'a>(app: &AppData, grid_size: u32) -> Element<'a, Message> {
    let icon_string = app
        .icon
        .clone()
        .map(|p| {
            get_icon_path(p.content)
                .map_or("unknown.svg".into(), |p| p.to_string_lossy().to_string())
        })
        .unwrap_or("unknown.svg".into());
    let extention = icon_string.rsplit_once(".").unwrap().1;
    let focused = app.windows.iter().any(|info| info.focused);
    let range = app.windows.get(0..3).unwrap_or(app.windows.as_slice());

    let container_id = widget::container::Id::new(app.id.clone());

    let tile_container = container(
        MouseArea::new(
            button(stack![
                container(if extention == "png" {
                    Into::<Element<Message>>::into(
                        container(image(icon_string).width(Length::Shrink))
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center),
                    )
                } else {
                    container(svg(icon_string).width(Length::Shrink))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .into()
                },)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center)
                .width(Length::Shrink)
                .height(Length::Fill),
                container(if !app.windows.is_empty() {
                    if !app.windows.iter().any(|w| w.focused) {
                        container(Space::new(1, 1))
                            .width(14)
                            .height(4)
                            .style(move |theme| app_tile_indicator_style(theme, focused))
                            .into()
                    } else {
                        container(if app.windows.len() <= 3 {
                            container(
                                row(range.iter().map(|_| {
                                    container(Space::new(1, 1))
                                        .width(4)
                                        .height(4)
                                        .style(move |theme| {
                                            app_tile_indicator_style(theme, focused)
                                        })
                                        .into()
                                }))
                                .spacing(4),
                            )
                        } else {
                            container(Space::new(1, 1))
                                .width(14)
                                .height(4)
                                .style(move |theme| app_tile_indicator_style(theme, focused))
                        })
                        .into()
                    }
                } else {
                    Into::<Element<Message>>::into(Space::new(1, 1))
                })
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .width(Length::Fill)
                .height(Length::Fill)
            ])
            .style(move |theme, status| {
                if focused {
                    active_app_tile_style(theme, status)
                } else {
                    app_tile_style(theme, status)
                }
            })
            .on_press(Message::AppTilePressed(app.clone())),
        )
        .on_right_press(Message::OpenPopupAt(
            container_id,
            WindowInfo::AppPopup(app.clone()),
        )),
    )
    .width(grid_size as f32)
    .height(grid_size as f32)
    .id(widget::container::Id::new(app.id.clone()));

    tile_container.into()
}

fn app_tile_indicator_style(theme: &iced::Theme, focused: bool) -> container::Style {
    container::Style {
        background: Some(if focused {
            iced::Background::Color(theme.palette().primary)
        } else {
            iced::Background::Color(iced::Color::WHITE).scale_alpha(0.3)
        }),
        border: iced::Border::default().rounded(Radius::new(4)),
        ..Default::default()
    }
}

fn app_tile_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button::Style {
            text_color: theme.palette().text,
            background: Some(iced::Background::Color(Color::WHITE).scale_alpha(0.05)),
            border: Border {
                color: Color::TRANSPARENT,
                radius: Radius::new(8),
                width: 0.0,
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            text_color: theme.palette().text,
            background: Some(Background::Color(Color::WHITE).scale_alpha(0.1)),
            border: Border {
                color: Color::TRANSPARENT,
                radius: Radius::new(8),
                width: 0.0,
            },
            shadow: Shadow::default(),
        },
        _ => button::Style {
            text_color: theme.palette().text,
            background: Some(Background::Color(Color::TRANSPARENT)),
            border: Border {
                color: Color::TRANSPARENT,
                radius: Radius::new(8),
                width: 0.0,
            },
            shadow: Shadow::default(),
        },
    }
}

fn active_app_tile_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button::Style {
            text_color: theme.palette().text,
            background: Some(Background::Color(Color::WHITE).scale_alpha(0.1)),
            border: Border {
                color: Color::TRANSPARENT,
                radius: Radius::new(8),
                width: 0.0,
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            text_color: theme.palette().text,
            background: Some(Background::Color(Color::WHITE).scale_alpha(0.1)),
            border: Border {
                color: Color::TRANSPARENT,
                radius: Radius::new(8),
                width: 0.0,
            },
            shadow: Shadow::default(),
        },
        _ => button::Style {
            text_color: theme.palette().text,
            background: Some(Background::Color(Color::WHITE).scale_alpha(0.05)),
            border: Border {
                color: Color::TRANSPARENT,
                radius: Radius::new(8),
                width: 0.0,
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn theme() -> iced::Theme {
    theme::Theme::custom(
        "azalea".to_string(),
        Palette {
            background: iced::Color {
                r: 29.0 / 255.0,
                g: 37.0 / 255.0,
                b: 41.0 / 255.0,
                a: 1.0,
            },
            text: iced::Color::WHITE,
            primary: iced::Color {
                r: 45.0 / 255.0,
                g: 148.0 / 255.0,
                b: 233.0 / 255.0,
                a: 1.0,
            },
            success: iced::Color {
                r: 2.0 / 255.0,
                g: 160.0 / 255.0,
                b: 86.0 / 255.0,
                a: 1.0 / 255.0,
            },
            danger: iced::Color {
                r: 210.0 / 255.0,
                g: 117.0 / 255.0,
                b: 112.0 / 255.0,
                a: 1.0 / 255.0,
            },
            // warning: iced::Color {
            //     r: 210.0 / 255.0,
            //     g: 117.0 / 255.0,
            //     b: 112.0 / 255.0,
            //     a: 1.0 / 255.0,
            // },
        },
    )
}
