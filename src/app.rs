// SPDX-License-Identifier: MPL-2.0

use crate::config::Config;
use crate::fl;
use crate::game::{Card, Color as CardColor, GameState, Suit};
use cosmic::app::context_drawer;
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::{Alignment, Background, Color, Length, Subscription};
use cosmic::prelude::*;
use cosmic::widget::{self, about::About, menu};
use std::collections::HashMap;

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const APP_ICON: &[u8] = include_bytes!("../resources/icons/hicolor/scalable/apps/icon.svg");

const CARD_WIDTH: f32 = 96.0;
const CARD_HEIGHT: f32 = 68.0;
const CARD_STACK_HEIGHT: f32 = 40.0;

/// Current card or sequence selected by the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selection {
    Waste,
    Tableau { col: usize, card_idx: usize },
    Foundation(usize),
}

/// The application model stores app-specific state used to describe its interface and
/// drive its logic.
pub struct AppModel {
    /// Application state which is managed by the COSMIC runtime.
    core: cosmic::Core,
    /// Display a context drawer with the designated page if defined.
    context_page: ContextPage,
    /// The about page for this app.
    about: About,
    /// Key bindings for the application's menu bar.
    key_binds: HashMap<menu::KeyBind, MenuAction>,
    /// Configuration data that persists between application runs.
    config: Config,
    /// Pure Klondike Solitaire game state.
    game: GameState,
    /// Currently selected card or sequence.
    selection: Option<Selection>,
}

/// Messages emitted by the application and its widgets.
#[derive(Debug, Clone)]
pub enum Message {
    LaunchUrl(String),
    ToggleContextPage(ContextPage),
    UpdateConfig(Config),
    NewGame,
    DrawStock,
    ClickWaste,
    ClickFoundation(usize),
    ClickTableauCard { col: usize, card_idx: usize },
    ClickEmptyColumn(usize),
    SendSelectedToFoundation,
}

/// Create a COSMIC application from the app model
impl cosmic::Application for AppModel {
    /// The async executor that will be used to run your application's commands.
    type Executor = cosmic::executor::Default;

    /// Data that your application receives to its init method.
    type Flags = ();

    /// Messages which the application and its widgets will emit.
    type Message = Message;

    /// Unique identifier in RDNN (reverse domain name notation) format.
    const APP_ID: &'static str = "io.github.srmarinello.cosmic-solitaire";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    /// Initializes the application with any given flags and startup commands.
    fn init(
        core: cosmic::Core,
        _flags: Self::Flags,
    ) -> (Self, Task<cosmic::Action<Self::Message>>) {
        let about = About::default()
            .name(fl!("app-title"))
            .icon(widget::icon::from_svg_bytes(APP_ICON))
            .version(env!("CARGO_PKG_VERSION"))
            .links([(fl!("repository"), REPOSITORY)])
            .license(env!("CARGO_PKG_LICENSE"));

        let mut app = AppModel {
            core,
            context_page: ContextPage::default(),
            about,
            key_binds: HashMap::new(),
            config: cosmic_config::Config::new(Self::APP_ID, Config::VERSION)
                .map(|context| match Config::get_entry(&context) {
                    Ok(config) => config,
                    Err((_errors, config)) => config,
                })
                .unwrap_or_default(),
            game: GameState::new(),
            selection: None,
        };

        let command = app.update_title();
        (app, command)
    }

    /// Elements to pack at the start of the header bar.
    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        let menu_bar = menu::bar(vec![menu::Tree::with_children(
            menu::root(fl!("view")).apply(Element::from),
            menu::items(
                &self.key_binds,
                vec![menu::Item::Button(fl!("about"), None, MenuAction::About)],
            ),
        )]);

        vec![menu_bar.into()]
    }

    /// Elements to pack at the end of the header bar.
    fn header_end(&self) -> Vec<Element<'_, Self::Message>> {
        let space_xs = cosmic::theme::spacing().space_xs;

        let mut controls = widget::row::with_capacity(3)
            .align_y(Alignment::Center)
            .spacing(space_xs);

        if self.selected_can_auto_foundation() {
            controls = controls.push(
                widget::button::standard("→ Fundação")
                    .on_press(Message::SendSelectedToFoundation),
            );
        }

        let moves_badge = widget::container(widget::text::body(format!(
            "Movimentos: {}",
            self.game.moves
        )))
        .padding([4, 10])
        .class(cosmic::theme::Container::Card);

        controls = controls
            .push(moves_badge)
            .push(widget::button::suggested("Novo Jogo").on_press(Message::NewGame));

        vec![controls.into()]
    }

    /// Display a context drawer if the context page is requested.
    fn context_drawer(&self) -> Option<context_drawer::ContextDrawer<'_, Self::Message>> {
        if !self.core.window.show_context {
            return None;
        }

        Some(match self.context_page {
            ContextPage::About => context_drawer::about(
                &self.about,
                |url| Message::LaunchUrl(url.to_string()),
                Message::ToggleContextPage(ContextPage::About),
            ),
        })
    }

    /// Describes the interface based on the current state of the application model.
    fn view(&self) -> Element<'_, Self::Message> {
        let spacing = cosmic::theme::spacing();

        let mut board = widget::column::with_capacity(3)
            .spacing(spacing.space_m)
            .width(Length::Fill)
            .height(Length::Fill);

        if self.game.is_won() {
            let win_banner = widget::container(
                widget::row::with_capacity(3)
                    .push(widget::text::title3(format!(
                        "Parabéns! Você venceu a partida em {} movimentos!",
                        self.game.moves
                    )))
                    .push(widget::space::horizontal())
                    .push(widget::button::suggested("Jogar Novamente").on_press(Message::NewGame))
                    .align_y(Alignment::Center)
                    .spacing(spacing.space_s),
            )
            .padding(spacing.space_s)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Primary);

            board = board.push(win_banner);
        }

        board = board.push(self.view_top_row());
        board = board.push(widget::scrollable(self.view_tableau_row()).height(Length::Fill));

        widget::container(board)
            .padding(spacing.space_m)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Register subscriptions for this application.
    fn subscription(&self) -> Subscription<Self::Message> {
        self.core()
            .watch_config::<Config>(Self::APP_ID)
            .map(|update| Message::UpdateConfig(update.config))
    }

    /// Handles messages emitted by the application and its widgets.
    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        match message {
            Message::NewGame => {
                self.game = GameState::new();
                self.selection = None;
            }

            Message::DrawStock => {
                self.selection = None;
                let _ = self.game.draw_from_stock();
            }

            Message::ClickWaste => {
                if self.game.waste.is_empty() {
                    self.selection = None;
                } else if self.selection == Some(Selection::Waste) {
                    let _ = self.game.auto_move_waste_to_foundation();
                    self.selection = None;
                } else {
                    self.selection = Some(Selection::Waste);
                }
            }

            Message::ClickFoundation(foundation_idx) => match self.selection {
                Some(Selection::Waste) => {
                    if self.game.move_waste_to_foundation(foundation_idx).is_ok() {
                        self.selection = None;
                    } else if !self.game.foundations[foundation_idx].is_empty() {
                        self.selection = Some(Selection::Foundation(foundation_idx));
                    } else {
                        self.selection = None;
                    }
                }
                Some(Selection::Tableau { col, card_idx })
                    if card_idx + 1 == self.game.tableau[col].len() =>
                {
                    if self
                        .game
                        .move_tableau_to_foundation(col, foundation_idx)
                        .is_ok()
                    {
                        self.selection = None;
                    } else if !self.game.foundations[foundation_idx].is_empty() {
                        self.selection = Some(Selection::Foundation(foundation_idx));
                    } else {
                        self.selection = None;
                    }
                }
                Some(Selection::Foundation(prev_idx)) if prev_idx == foundation_idx => {
                    self.selection = None;
                }
                _ => {
                    if !self.game.foundations[foundation_idx].is_empty() {
                        self.selection = Some(Selection::Foundation(foundation_idx));
                    } else {
                        self.selection = None;
                    }
                }
            },

            Message::ClickTableauCard { col, card_idx } => {
                let is_face_up = self
                    .game
                    .tableau
                    .get(col)
                    .and_then(|c| c.get(card_idx))
                    .is_some_and(|card| card.face_up);

                if !is_face_up {
                    self.selection = None;
                    return Task::none();
                }

                match self.selection {
                    None => {
                        self.selection = Some(Selection::Tableau { col, card_idx });
                    }
                    Some(Selection::Tableau {
                        col: from_col,
                        card_idx: from_idx,
                    }) => {
                        if from_col == col && from_idx == card_idx {
                            if card_idx + 1 == self.game.tableau[col].len() {
                                let _ = self.game.auto_move_tableau_to_foundation(col);
                            }
                            self.selection = None;
                        } else if from_col == col {
                            self.selection = Some(Selection::Tableau { col, card_idx });
                        } else if self
                            .game
                            .move_tableau_to_tableau(from_col, from_idx, col)
                            .is_ok()
                        {
                            self.selection = None;
                        } else {
                            self.selection = Some(Selection::Tableau { col, card_idx });
                        }
                    }
                    Some(Selection::Waste) => {
                        if self.game.move_waste_to_tableau(col).is_ok() {
                            self.selection = None;
                        } else {
                            self.selection = Some(Selection::Tableau { col, card_idx });
                        }
                    }
                    Some(Selection::Foundation(foundation_idx)) => {
                        if self
                            .game
                            .move_foundation_to_tableau(foundation_idx, col)
                            .is_ok()
                        {
                            self.selection = None;
                        } else {
                            self.selection = Some(Selection::Tableau { col, card_idx });
                        }
                    }
                }
            }

            Message::ClickEmptyColumn(col) => {
                match self.selection {
                    Some(Selection::Waste) => {
                        let _ = self.game.move_waste_to_tableau(col);
                    }
                    Some(Selection::Tableau {
                        col: from_col,
                        card_idx,
                    }) => {
                        let _ = self.game.move_tableau_to_tableau(from_col, card_idx, col);
                    }
                    Some(Selection::Foundation(foundation_idx)) => {
                        let _ = self.game.move_foundation_to_tableau(foundation_idx, col);
                    }
                    None => {}
                }
                self.selection = None;
            }

            Message::SendSelectedToFoundation => {
                match self.selection {
                    Some(Selection::Waste) => {
                        let _ = self.game.auto_move_waste_to_foundation();
                    }
                    Some(Selection::Tableau { col, card_idx })
                        if card_idx + 1 == self.game.tableau[col].len() =>
                    {
                        let _ = self.game.auto_move_tableau_to_foundation(col);
                    }
                    _ => {}
                }
                self.selection = None;
            }

            Message::ToggleContextPage(context_page) => {
                if self.context_page == context_page {
                    self.core.window.show_context = !self.core.window.show_context;
                } else {
                    self.context_page = context_page;
                    self.core.window.show_context = true;
                }
            }

            Message::UpdateConfig(config) => {
                self.config = config;
            }

            Message::LaunchUrl(url) => match open::that_detached(&url) {
                Ok(()) => {}
                Err(err) => {
                    eprintln!("failed to open {url:?}: {err}");
                }
            },
        }
        Task::none()
    }
}

impl AppModel {
    /// Updates the header and window titles.
    pub fn update_title(&mut self) -> Task<cosmic::Action<Message>> {
        let window_title = fl!("app-title");

        if let Some(id) = self.core.main_window_id() {
            self.set_window_title(window_title, id)
        } else {
            Task::none()
        }
    }

    fn selected_can_auto_foundation(&self) -> bool {
        let card = match self.selection {
            Some(Selection::Waste) => self.game.waste.last().copied(),
            Some(Selection::Tableau { col, card_idx })
                if self
                    .game
                    .tableau
                    .get(col)
                    .is_some_and(|c| card_idx + 1 == c.len()) =>
            {
                self.game.tableau[col].last().copied()
            }
            _ => None,
        };

        card.is_some_and(|c| self.game.find_valid_foundation(c).is_some())
    }

    fn view_top_row(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();

        // Stock pile button (1 card per click, or recycle when empty)
        let stock_widget = if self.game.stock.is_empty() {
            let label = if self.game.waste.is_empty() {
                "Vazio".to_owned()
            } else {
                "↺ Reciclar".to_owned()
            };
            let btn = empty_slot_button(label, CARD_WIDTH, CARD_HEIGHT);
            if self.game.waste.is_empty() {
                btn
            } else {
                btn.on_press(Message::DrawStock)
            }
        } else {
            card_back_button(
                format!("[ ### ]\n({})", self.game.stock.len()),
                CARD_WIDTH,
                CARD_HEIGHT,
            )
            .on_press(Message::DrawStock)
        };

        // Waste pile button
        let waste_selected = self.selection == Some(Selection::Waste);
        let waste_widget = if let Some(&top_card) = self.game.waste.last() {
            face_up_card_button(top_card, waste_selected, CARD_WIDTH, CARD_HEIGHT)
                .on_press(Message::ClickWaste)
        } else {
            empty_slot_button("Descarte".to_owned(), CARD_WIDTH, CARD_HEIGHT)
        };

        // 4 Foundation slots on the right
        let mut foundations_row = widget::row::with_capacity(4).spacing(spacing.space_xs);
        for (idx, pile) in self.game.foundations.iter().enumerate() {
            let is_selected = self.selection == Some(Selection::Foundation(idx));
            let placeholder_suit = Suit::ALL[idx].symbol();
            let slot = if let Some(&top_card) = pile.last() {
                face_up_card_button(top_card, is_selected, CARD_WIDTH, CARD_HEIGHT)
                    .on_press(Message::ClickFoundation(idx))
            } else {
                empty_slot_button(format!("A {placeholder_suit}"), CARD_WIDTH, CARD_HEIGHT)
                    .on_press(Message::ClickFoundation(idx))
            };
            foundations_row = foundations_row.push(slot);
        }

        widget::row::with_capacity(4)
            .push(stock_widget)
            .push(waste_widget)
            .push(widget::space::horizontal())
            .push(foundations_row)
            .align_y(Alignment::Center)
            .spacing(spacing.space_xs)
            .width(Length::Fill)
            .into()
    }

    fn view_tableau_row(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();
        let mut tableau_row = widget::row::with_capacity(7)
            .spacing(spacing.space_xs)
            .width(Length::Fill)
            .align_y(Alignment::Start);

        for (col_idx, column) in self.game.tableau.iter().enumerate() {
            let mut col_widget = widget::column::with_capacity(column.len().max(1))
                .spacing(4)
                .width(Length::Fill)
                .align_x(Alignment::Center);

            if column.is_empty() {
                let empty_btn = empty_slot_button("K".to_owned(), CARD_WIDTH, CARD_HEIGHT)
                    .width(Length::Fill)
                    .on_press(Message::ClickEmptyColumn(col_idx));
                col_widget = col_widget.push(empty_btn);
            } else {
                let last_idx = column.len() - 1;
                for (card_idx, &card) in column.iter().enumerate() {
                    let height = if card_idx == last_idx {
                        CARD_HEIGHT
                    } else {
                        CARD_STACK_HEIGHT
                    };

                    if card.face_up {
                        let is_selected = matches!(
                            self.selection,
                            Some(Selection::Tableau {
                                col: sel_col,
                                card_idx: sel_idx,
                            }) if sel_col == col_idx && card_idx >= sel_idx
                        );
                        let card_btn =
                            face_up_card_button(card, is_selected, CARD_WIDTH, height)
                                .width(Length::Fill)
                                .on_press(Message::ClickTableauCard {
                                    col: col_idx,
                                    card_idx,
                                });
                        col_widget = col_widget.push(card_btn);
                    } else {
                        let back = card_back_container("[ ### ]", height);
                        col_widget = col_widget.push(back);
                    }
                }
            }

            tableau_row = tableau_row.push(col_widget);
        }

        tableau_row.into()
    }
}

fn format_card_label(card: Card) -> String {
    format!("{} {}", card.rank.label(), card.suit.symbol())
}

fn card_suit_color(card: Card) -> Color {
    match card.color() {
        CardColor::Red => Color::from_rgb(0.80, 0.12, 0.16),
        CardColor::Black => Color::from_rgb(0.12, 0.13, 0.16),
    }
}

fn face_up_card_button<'a>(
    card: Card,
    selected: bool,
    width: f32,
    height: f32,
) -> widget::Button<'a, Message> {
    let text_color = card_suit_color(card);
    let content = widget::container(
        widget::text(format_card_label(card))
            .size(16)
            .class(cosmic::theme::Text::Color(text_color)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Horizontal::Center)
    .align_y(Vertical::Center);

    widget::button::custom(content)
        .width(width)
        .height(height)
        .padding([4, 6])
        .class(face_up_card_style(selected))
}

fn card_back_button<'a>(label: String, width: f32, height: f32) -> widget::Button<'a, Message> {
    let content = widget::container(
        widget::text(label)
            .size(14)
            .class(cosmic::theme::Text::Color(Color::from_rgb(0.84, 0.90, 0.98))),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Horizontal::Center)
    .align_y(Vertical::Center);

    widget::button::custom(content)
        .width(width)
        .height(height)
        .padding([4, 6])
        .class(card_back_style())
}

fn card_back_container<'a>(label: &'a str, height: f32) -> Element<'a, Message> {
    widget::container(
        widget::text(label)
            .size(13)
            .class(cosmic::theme::Text::Color(Color::from_rgb(0.76, 0.84, 0.95))),
    )
    .width(Length::Fill)
    .height(height)
    .align_x(Horizontal::Center)
    .align_y(Vertical::Center)
    .class(cosmic::theme::Container::custom(|_| {
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(Color::from_rgb(0.16, 0.25, 0.42))),
            border: cosmic::iced::Border {
                color: Color::from_rgb(0.28, 0.40, 0.60),
                width: 1.0,
                radius: Radius::from(8.0),
            },
            ..Default::default()
        }
    }))
    .into()
}

fn empty_slot_button<'a>(label: String, width: f32, height: f32) -> widget::Button<'a, Message> {
    let content = widget::container(widget::text::body(label))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);

    widget::button::custom(content)
        .width(width)
        .height(height)
        .padding([4, 6])
        .class(empty_slot_style())
}

fn face_up_card_style(selected: bool) -> cosmic::theme::Button {
    let make_style = move |theme: &cosmic::Theme, overlay_alpha: f32| {
        let mut style = widget::button::Style::new();
        style.background = Some(Background::Color(Color::from_rgb(0.97, 0.97, 0.95)));
        style.border_radius = Radius::from(8.0);
        if selected {
            style.border_width = 3.0;
            style.border_color = Color::from(theme.cosmic().accent_color());
            style.outline_width = 1.0;
            style.outline_color = Color::from_rgb(0.98, 0.82, 0.20);
        } else {
            style.border_width = 1.0;
            style.border_color = Color::from_rgb(0.72, 0.72, 0.70);
        }
        if overlay_alpha > 0.0 {
            style.overlay = Some(Background::Color(Color::from_rgba(
                0.0,
                0.0,
                0.0,
                overlay_alpha,
            )));
        }
        style
    };

    cosmic::theme::Button::Custom {
        active: Box::new(move |_, theme| make_style(theme, 0.0)),
        disabled: Box::new(move |theme| make_style(theme, 0.0)),
        hovered: Box::new(move |_, theme| make_style(theme, 0.06)),
        pressed: Box::new(move |_, theme| make_style(theme, 0.12)),
    }
}

fn card_back_style() -> cosmic::theme::Button {
    let make_style = |overlay_alpha: f32| {
        let mut style = widget::button::Style::new();
        style.background = Some(Background::Color(Color::from_rgb(0.16, 0.25, 0.42)));
        style.border_radius = Radius::from(8.0);
        style.border_width = 1.0;
        style.border_color = Color::from_rgb(0.32, 0.46, 0.68);
        if overlay_alpha > 0.0 {
            style.overlay = Some(Background::Color(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                overlay_alpha,
            )));
        }
        style
    };

    cosmic::theme::Button::Custom {
        active: Box::new(move |_, _| make_style(0.0)),
        disabled: Box::new(move |_| make_style(0.0)),
        hovered: Box::new(move |_, _| make_style(0.08)),
        pressed: Box::new(move |_, _| make_style(0.15)),
    }
}

fn empty_slot_style() -> cosmic::theme::Button {
    let make_style = |theme: &cosmic::Theme, overlay_alpha: f32| {
        let cosmic = theme.cosmic();
        let mut style = widget::button::Style::new();
        style.background = Some(Background::Color(Color::from(cosmic.bg_component_color())));
        style.border_radius = Radius::from(8.0);
        style.border_width = 1.5;
        style.border_color = Color::from(cosmic.background(false).divider);
        style.text_color = Some(Color::from(cosmic.on_bg_color()));
        if overlay_alpha > 0.0 {
            style.overlay = Some(Background::Color(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                overlay_alpha,
            )));
        }
        style
    };

    cosmic::theme::Button::Custom {
        active: Box::new(move |_, theme| make_style(theme, 0.0)),
        disabled: Box::new(move |theme| make_style(theme, 0.0)),
        hovered: Box::new(move |_, theme| make_style(theme, 0.06)),
        pressed: Box::new(move |_, theme| make_style(theme, 0.12)),
    }
}

/// The context page to display in the context drawer.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum ContextPage {
    #[default]
    About,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuAction {
    About,
}

impl menu::action::MenuAction for MenuAction {
    type Message = Message;

    fn message(&self) -> Self::Message {
        match self {
            MenuAction::About => Message::ToggleContextPage(ContextPage::About),
        }
    }
}
