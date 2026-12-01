// SPDX-License-Identifier: MPL-2.0

//! Pure Klondike Solitaire game logic with no UI dependencies.

use rand::Rng;
use rand::seq::SliceRandom;
use std::fmt;

/// Card color derived from its suit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    Red,
    Black,
}

/// The four standard playing card suits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Suit {
    /// Copas
    Hearts,
    /// Ouros
    Diamonds,
    /// Espadas
    Spades,
    /// Paus
    Clubs,
}

impl Suit {
    /// All four suits in fixed order.
    pub const ALL: [Suit; 4] = [Suit::Hearts, Suit::Diamonds, Suit::Spades, Suit::Clubs];

    /// Returns the color (`Red` or `Black`) of this suit.
    #[must_use]
    pub const fn color(self) -> Color {
        match self {
            Suit::Hearts | Suit::Diamonds => Color::Red,
            Suit::Spades | Suit::Clubs => Color::Black,
        }
    }

    /// Returns the Unicode symbol for this suit.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Suit::Hearts => "♥",
            Suit::Diamonds => "♦",
            Suit::Spades => "♠",
            Suit::Clubs => "♣",
        }
    }
}

/// Playing card rank from Ace (1) through King (13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Rank {
    Ace = 1,
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Jack = 11,
    Queen = 12,
    King = 13,
}

impl Rank {
    /// All thirteen ranks in ascending order from Ace to King.
    pub const ALL: [Rank; 13] = [
        Rank::Ace,
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
    ];

    /// Numeric value from 1 (Ace) to 13 (King).
    #[must_use]
    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Short display label (`"A"`, `"2"`..`"10"`, `"J"`, `"Q"`, `"K"`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Rank::Ace => "A",
            Rank::Two => "2",
            Rank::Three => "3",
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
            Rank::Ten => "10",
            Rank::Jack => "J",
            Rank::Queen => "Q",
            Rank::King => "K",
        }
    }
}

/// A single playing card with suit, rank, and visibility state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
    pub face_up: bool,
}

impl Card {
    /// Creates a new card with the given suit, rank, and face-up state.
    #[must_use]
    pub const fn new(suit: Suit, rank: Rank, face_up: bool) -> Self {
        Self {
            suit,
            rank,
            face_up,
        }
    }

    /// Returns the color of the card.
    #[must_use]
    pub const fn color(self) -> Color {
        self.suit.color()
    }

    /// Checks whether `self` can be placed directly onto `target` in a tableau column.
    #[must_use]
    pub const fn can_place_on_tableau(self, target: Card) -> bool {
        target.face_up
            && !matches!(
                (self.color(), target.color()),
                (Color::Red, Color::Red) | (Color::Black, Color::Black)
            )
            && self.rank.value() + 1 == target.rank.value()
    }

    /// Checks whether `self` can be placed on top of a foundation pile.
    #[must_use]
    pub fn can_place_on_foundation(self, top: Option<Card>) -> bool {
        match top {
            None => self.rank == Rank::Ace,
            Some(top_card) => {
                self.suit == top_card.suit && self.rank.value() == top_card.rank.value() + 1
            }
        }
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.face_up {
            write!(f, "{}{}", self.rank.label(), self.suit.symbol())
        } else {
            write!(f, "??")
        }
    }
}

/// Errors returned when an action violates Klondike Solitaire rules or indices are invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    InvalidColumn(usize),
    InvalidFoundation(usize),
    InvalidCardIndex(usize),
    SameColumn,
    EmptyStockAndWaste,
    EmptyWaste,
    EmptyColumn,
    EmptyFoundation,
    CardFaceDown,
    InvalidSequence,
    InvalidTableauMove,
    InvalidFoundationMove,
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::InvalidColumn(col) => write!(f, "invalid tableau column index: {col}"),
            MoveError::InvalidFoundation(idx) => write!(f, "invalid foundation index: {idx}"),
            MoveError::InvalidCardIndex(idx) => write!(f, "invalid card index: {idx}"),
            MoveError::SameColumn => write!(f, "source and destination columns cannot be the same"),
            MoveError::EmptyStockAndWaste => write!(f, "both stock and waste piles are empty"),
            MoveError::EmptyWaste => write!(f, "waste pile is empty"),
            MoveError::EmptyColumn => write!(f, "source tableau column is empty"),
            MoveError::EmptyFoundation => write!(f, "source foundation pile is empty"),
            MoveError::CardFaceDown => write!(f, "cannot move a face-down card"),
            MoveError::InvalidSequence => {
                write!(f, "selected cards do not form a valid tableau sequence")
            }
            MoveError::InvalidTableauMove => write!(f, "card cannot be placed on target column"),
            MoveError::InvalidFoundationMove => {
                write!(f, "card cannot be placed on target foundation")
            }
        }
    }
}

impl std::error::Error for MoveError {}

/// Complete state of a Klondike Solitaire game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    /// Face-down draw pile; the top card is the last element.
    pub stock: Vec<Card>,
    /// Face-up waste pile; the top (playable) card is the last element.
    pub waste: Vec<Card>,
    /// Four ascending same-suit foundation piles (Ace through King).
    pub foundations: [Vec<Card>; 4],
    /// Seven tableau columns; the bottom-most/playable card is the last element.
    pub tableau: [Vec<Card>; 7],
    /// Total number of completed actions (draws, recycles, and card moves).
    pub moves: u32,
}

/// Builds a standard, unshuffled 52-card deck with all cards face-down.
#[must_use]
pub fn create_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(52);
    for suit in Suit::ALL {
        for rank in Rank::ALL {
            deck.push(Card::new(suit, rank, false));
        }
    }
    deck
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

impl GameState {
    /// Creates a new shuffled Klondike game using the thread-local RNG.
    #[must_use]
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        Self::new_with_rng(&mut rng)
    }

    /// Creates a new shuffled Klondike game using the provided RNG.
    #[must_use]
    pub fn new_with_rng<R: Rng + ?Sized>(rng: &mut R) -> Self {
        let mut deck = create_deck();
        deck.shuffle(rng);
        Self::deal_from_deck(deck)
    }

    /// Deals a Klondike initial layout from a 52-card deck.
    ///
    /// - Tableau columns `0..7` receive `1..=7` cards respectively, with only the top card face-up.
    /// - The 4 foundations start empty.
    /// - The remaining 24 cards are placed face-down in `stock`.
    ///
    /// # Panics
    ///
    /// Panics if `deck.len() != 52`.
    #[must_use]
    pub fn deal_from_deck(mut deck: Vec<Card>) -> Self {
        assert_eq!(deck.len(), 52, "Klondike requires a 52-card deck");

        let mut tableau: [Vec<Card>; 7] = Default::default();
        for (col_idx, column) in tableau.iter_mut().enumerate() {
            let count = col_idx + 1;
            for card_pos in 0..count {
                let mut card = deck.pop().expect("deck verified to have 52 cards");
                card.face_up = card_pos == count - 1;
                column.push(card);
            }
        }

        // Remaining 24 cards stay face-down in stock.
        for card in &mut deck {
            card.face_up = false;
        }

        Self {
            stock: deck,
            waste: Vec::new(),
            foundations: Default::default(),
            tableau,
            moves: 0,
        }
    }

    /// Draws one card from `stock` to `waste` (face-up), or recycles `waste` back
    /// into `stock` (face-down, preserving draw order) when `stock` is empty.
    pub fn draw_from_stock(&mut self) -> Result<(), MoveError> {
        if let Some(mut card) = self.stock.pop() {
            card.face_up = true;
            self.waste.push(card);
            self.moves += 1;
            return Ok(());
        }

        if self.waste.is_empty() {
            return Err(MoveError::EmptyStockAndWaste);
        }

        while let Some(mut card) = self.waste.pop() {
            card.face_up = false;
            self.stock.push(card);
        }
        self.moves += 1;
        Ok(())
    }

    /// Moves a face-up card (and any valid sequence on top of it) from `from_col`
    /// starting at `card_index` onto `to_col`.
    pub fn move_tableau_to_tableau(
        &mut self,
        from_col: usize,
        card_index: usize,
        to_col: usize,
    ) -> Result<(), MoveError> {
        Self::validate_col(from_col)?;
        Self::validate_col(to_col)?;
        if from_col == to_col {
            return Err(MoveError::SameColumn);
        }

        let source_slice = self.tableau[from_col]
            .get(card_index..)
            .ok_or(MoveError::InvalidCardIndex(card_index))?;

        let moving_lead = *source_slice
            .first()
            .ok_or(MoveError::InvalidCardIndex(card_index))?;
        if !moving_lead.face_up {
            return Err(MoveError::CardFaceDown);
        }
        if !Self::is_valid_tableau_run(source_slice) {
            return Err(MoveError::InvalidSequence);
        }

        if !Self::can_place_on_column(moving_lead, &self.tableau[to_col]) {
            return Err(MoveError::InvalidTableauMove);
        }

        let moved = self.tableau[from_col].split_off(card_index);
        self.tableau[to_col].extend(moved);
        self.reveal_top_card(from_col);
        self.moves += 1;
        Ok(())
    }

    /// Moves the top card from `waste` onto tableau column `to_col`.
    pub fn move_waste_to_tableau(&mut self, to_col: usize) -> Result<(), MoveError> {
        Self::validate_col(to_col)?;
        let card = *self.waste.last().ok_or(MoveError::EmptyWaste)?;

        if !Self::can_place_on_column(card, &self.tableau[to_col]) {
            return Err(MoveError::InvalidTableauMove);
        }

        self.waste.pop();
        self.tableau[to_col].push(card);
        self.moves += 1;
        Ok(())
    }

    /// Moves the top card from `waste` onto foundation `foundation_idx`.
    pub fn move_waste_to_foundation(&mut self, foundation_idx: usize) -> Result<(), MoveError> {
        Self::validate_foundation(foundation_idx)?;
        let card = *self.waste.last().ok_or(MoveError::EmptyWaste)?;

        if !card.can_place_on_foundation(self.foundations[foundation_idx].last().copied()) {
            return Err(MoveError::InvalidFoundationMove);
        }

        self.waste.pop();
        self.foundations[foundation_idx].push(card);
        self.moves += 1;
        Ok(())
    }

    /// Moves the top card from tableau column `from_col` onto foundation `foundation_idx`.
    pub fn move_tableau_to_foundation(
        &mut self,
        from_col: usize,
        foundation_idx: usize,
    ) -> Result<(), MoveError> {
        Self::validate_col(from_col)?;
        Self::validate_foundation(foundation_idx)?;

        let card = *self.tableau[from_col]
            .last()
            .ok_or(MoveError::EmptyColumn)?;
        if !card.face_up {
            return Err(MoveError::CardFaceDown);
        }

        if !card.can_place_on_foundation(self.foundations[foundation_idx].last().copied()) {
            return Err(MoveError::InvalidFoundationMove);
        }

        self.tableau[from_col].pop();
        self.foundations[foundation_idx].push(card);
        self.reveal_top_card(from_col);
        self.moves += 1;
        Ok(())
    }

    /// Moves the top card from foundation `foundation_idx` back onto tableau column `to_col`.
    pub fn move_foundation_to_tableau(
        &mut self,
        foundation_idx: usize,
        to_col: usize,
    ) -> Result<(), MoveError> {
        Self::validate_foundation(foundation_idx)?;
        Self::validate_col(to_col)?;

        let card = *self.foundations[foundation_idx]
            .last()
            .ok_or(MoveError::EmptyFoundation)?;

        if !Self::can_place_on_column(card, &self.tableau[to_col]) {
            return Err(MoveError::InvalidTableauMove);
        }

        self.foundations[foundation_idx].pop();
        self.tableau[to_col].push(card);
        self.moves += 1;
        Ok(())
    }

    /// Returns the index of a foundation pile that can accept `card`, preferring
    /// an existing matching-suit pile before an empty slot.
    #[must_use]
    pub fn find_valid_foundation(&self, card: Card) -> Option<usize> {
        if let Some(idx) = self.foundations.iter().position(|pile| {
            pile.last()
                .is_some_and(|top| card.can_place_on_foundation(Some(*top)))
        }) {
            return Some(idx);
        }

        self.foundations
            .iter()
            .position(|pile| pile.is_empty() && card.can_place_on_foundation(None))
    }

    /// Automatically moves the top card of `waste` to a valid foundation pile.
    pub fn auto_move_waste_to_foundation(&mut self) -> Result<usize, MoveError> {
        let card = *self.waste.last().ok_or(MoveError::EmptyWaste)?;
        let idx = self
            .find_valid_foundation(card)
            .ok_or(MoveError::InvalidFoundationMove)?;
        self.move_waste_to_foundation(idx)?;
        Ok(idx)
    }

    /// Automatically moves the top face-up card of `from_col` to a valid foundation pile.
    pub fn auto_move_tableau_to_foundation(&mut self, from_col: usize) -> Result<usize, MoveError> {
        Self::validate_col(from_col)?;
        let card = *self.tableau[from_col]
            .last()
            .ok_or(MoveError::EmptyColumn)?;
        if !card.face_up {
            return Err(MoveError::CardFaceDown);
        }
        let idx = self
            .find_valid_foundation(card)
            .ok_or(MoveError::InvalidFoundationMove)?;
        self.move_tableau_to_foundation(from_col, idx)?;
        Ok(idx)
    }

    /// Returns `true` when all four foundations contain all 13 cards (52 total).
    #[must_use]
    pub fn is_won(&self) -> bool {
        self.foundations.iter().all(|pile| pile.len() == 13)
    }

    fn validate_col(col: usize) -> Result<(), MoveError> {
        if col < 7 {
            Ok(())
        } else {
            Err(MoveError::InvalidColumn(col))
        }
    }

    fn validate_foundation(idx: usize) -> Result<(), MoveError> {
        if idx < 4 {
            Ok(())
        } else {
            Err(MoveError::InvalidFoundation(idx))
        }
    }

    fn can_place_on_column(card: Card, column: &[Card]) -> bool {
        match column.last().copied() {
            None => card.rank == Rank::King,
            Some(target) => card.can_place_on_tableau(target),
        }
    }

    fn is_valid_tableau_run(cards: &[Card]) -> bool {
        cards.iter().all(|c| c.face_up)
            && cards
                .windows(2)
                .all(|pair| pair[1].can_place_on_tableau(pair[0]))
    }

    fn reveal_top_card(&mut self, col: usize) {
        if let Some(top) = self.tableau[col].last_mut() {
            top.face_up = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use std::collections::HashSet;

    fn empty_state() -> GameState {
        GameState {
            stock: Vec::new(),
            waste: Vec::new(),
            foundations: Default::default(),
            tableau: Default::default(),
            moves: 0,
        }
    }

    #[test]
    fn deck_has_52_unique_cards_face_down() {
        let deck = create_deck();
        assert_eq!(deck.len(), 52);
        assert!(deck.iter().all(|c| !c.face_up));

        let unique: HashSet<(Suit, Rank)> = deck.iter().map(|c| (c.suit, c.rank)).collect();
        assert_eq!(unique.len(), 52);
    }

    #[test]
    fn shuffle_and_initial_deal_are_valid() {
        let mut rng_a = StdRng::seed_from_u64(42);
        let mut rng_b = StdRng::seed_from_u64(99);

        let game_a = GameState::new_with_rng(&mut rng_a);
        let game_b = GameState::new_with_rng(&mut rng_b);

        // Different seeds should produce different deals.
        assert_ne!(game_a.stock, game_b.stock);

        // Verify tableau sizes 1..=7 and only top card face-up.
        let mut all_cards = Vec::new();
        for (col_idx, col) in game_a.tableau.iter().enumerate() {
            assert_eq!(col.len(), col_idx + 1);
            for (pos, card) in col.iter().enumerate() {
                assert_eq!(card.face_up, pos == col.len() - 1);
                all_cards.push((card.suit, card.rank));
            }
        }

        // Foundations empty, waste empty, stock has 24 face-down cards.
        assert!(game_a.foundations.iter().all(Vec::is_empty));
        assert!(game_a.waste.is_empty());
        assert_eq!(game_a.stock.len(), 24);
        assert!(game_a.stock.iter().all(|c| !c.face_up));

        for card in &game_a.stock {
            all_cards.push((card.suit, card.rank));
        }

        // All 52 unique cards must be accounted for without duplicates.
        assert_eq!(all_cards.len(), 52);
        let unique: HashSet<(Suit, Rank)> = all_cards.into_iter().collect();
        assert_eq!(unique.len(), 52);
    }

    #[test]
    fn draw_from_stock_and_recycle_waste() {
        let mut game = empty_state();
        let c1 = Card::new(Suit::Hearts, Rank::Ace, false);
        let c2 = Card::new(Suit::Spades, Rank::Two, false);
        let c3 = Card::new(Suit::Diamonds, Rank::Three, false);
        // c3 is on top of stock, so it will be drawn first.
        game.stock = vec![c1, c2, c3];

        assert!(game.draw_from_stock().is_ok());
        assert_eq!(game.stock.len(), 2);
        assert_eq!(game.waste, vec![Card::new(Suit::Diamonds, Rank::Three, true)]);

        assert!(game.draw_from_stock().is_ok());
        assert!(game.draw_from_stock().is_ok());
        assert!(game.stock.is_empty());
        assert_eq!(game.waste.len(), 3);

        // Next draw recycles waste back into stock preserving original draw order.
        assert!(game.draw_from_stock().is_ok());
        assert!(game.waste.is_empty());
        assert_eq!(game.stock, vec![c1, c2, c3]);
        assert!(game.stock.iter().all(|c| !c.face_up));

        // Drawing again yields c3 first.
        assert!(game.draw_from_stock().is_ok());
        assert_eq!(game.waste, vec![Card::new(Suit::Diamonds, Rank::Three, true)]);

        // Emptying both stock and waste returns EmptyStockAndWaste.
        game.stock.clear();
        game.waste.clear();
        assert_eq!(game.draw_from_stock(), Err(MoveError::EmptyStockAndWaste));
    }

    #[test]
    fn tableau_single_and_sequence_moves_and_auto_flip() {
        let mut game = empty_state();
        // Column 0 has a face-down card under a red Queen and black Jack sequence.
        game.tableau[0] = vec![
            Card::new(Suit::Clubs, Rank::Four, false),
            Card::new(Suit::Hearts, Rank::Queen, true),
            Card::new(Suit::Spades, Rank::Jack, true),
        ];
        // Column 1 has a black King.
        game.tableau[1] = vec![Card::new(Suit::Clubs, Rank::King, true)];

        // Valid sequence move: Q♥ + J♠ onto K♣.
        assert!(game.move_tableau_to_tableau(0, 1, 1).is_ok());
        assert_eq!(game.tableau[1].len(), 3);
        // Column 0's newly exposed card should flip face-up.
        assert_eq!(
            game.tableau[0],
            vec![Card::new(Suit::Clubs, Rank::Four, true)]
        );
    }

    #[test]
    fn invalid_tableau_moves_are_rejected() {
        let mut game = empty_state();
        game.tableau[0] = vec![
            Card::new(Suit::Clubs, Rank::Five, false),
            Card::new(Suit::Hearts, Rank::Queen, true),
        ];
        game.tableau[1] = vec![Card::new(Suit::Diamonds, Rank::King, true)]; // Same color (Red on Red)
        game.tableau[2] = vec![Card::new(Suit::Spades, Rank::Jack, true)]; // Wrong rank order

        // Cannot move face-down card.
        assert_eq!(
            game.move_tableau_to_tableau(0, 0, 3),
            Err(MoveError::CardFaceDown)
        );

        // Cannot move non-King onto empty column 3.
        assert_eq!(
            game.move_tableau_to_tableau(0, 1, 3),
            Err(MoveError::InvalidTableauMove)
        );

        // Cannot place Red Queen on Red King.
        assert_eq!(
            game.move_tableau_to_tableau(0, 1, 1),
            Err(MoveError::InvalidTableauMove)
        );

        // Cannot place Red Queen on Black Jack.
        assert_eq!(
            game.move_tableau_to_tableau(0, 1, 2),
            Err(MoveError::InvalidTableauMove)
        );

        // Moving King onto empty column succeeds.
        assert!(game.move_tableau_to_tableau(1, 0, 3).is_ok());
        assert!(game.tableau[1].is_empty());
        assert_eq!(
            game.tableau[3],
            vec![Card::new(Suit::Diamonds, Rank::King, true)]
        );

        // Same column move rejected.
        assert_eq!(
            game.move_tableau_to_tableau(3, 0, 3),
            Err(MoveError::SameColumn)
        );

        // Invalid column index rejected.
        assert_eq!(
            game.move_tableau_to_tableau(7, 0, 0),
            Err(MoveError::InvalidColumn(7))
        );
    }

    #[test]
    fn waste_to_tableau_moves() {
        let mut game = empty_state();
        game.waste = vec![
            Card::new(Suit::Hearts, Rank::Seven, true),
            Card::new(Suit::Spades, Rank::King, true),
        ];
        game.tableau[0] = vec![Card::new(Suit::Clubs, Rank::Eight, true)];

        // King from waste can move onto empty column 1.
        assert!(game.move_waste_to_tableau(1).is_ok());
        assert_eq!(
            game.tableau[1],
            vec![Card::new(Suit::Spades, Rank::King, true)]
        );

        // 7♥ from waste can move onto 8♣ in column 0.
        assert!(game.move_waste_to_tableau(0).is_ok());
        assert_eq!(game.tableau[0].len(), 2);

        // Empty waste fails.
        assert_eq!(game.move_waste_to_tableau(2), Err(MoveError::EmptyWaste));
    }

    #[test]
    fn foundation_moves_valid_and_invalid() {
        let mut game = empty_state();
        game.waste = vec![
            Card::new(Suit::Hearts, Rank::Two, true),
            Card::new(Suit::Spades, Rank::Ace, true),
        ];
        game.tableau[0] = vec![
            Card::new(Suit::Diamonds, Rank::Three, false),
            Card::new(Suit::Hearts, Rank::Ace, true),
        ];

        // Non-Ace cannot start an empty foundation.
        assert_eq!(
            game.move_waste_to_foundation(0),
            Ok(())
        ); // Ace of Spades -> foundation 0

        // 2♥ cannot go onto A♠ (different suit).
        assert_eq!(
            game.move_waste_to_foundation(0),
            Err(MoveError::InvalidFoundationMove)
        );

        // 2♥ cannot start empty foundation 1 either.
        assert_eq!(
            game.move_waste_to_foundation(1),
            Err(MoveError::InvalidFoundationMove)
        );

        // A♥ from tableau moves to foundation 1 and flips 3♦ in tableau[0].
        assert!(game.move_tableau_to_foundation(0, 1).is_ok());
        assert_eq!(
            game.tableau[0],
            vec![Card::new(Suit::Diamonds, Rank::Three, true)]
        );

        // Now 2♥ from waste can move onto A♥ in foundation 1.
        assert!(game.move_waste_to_foundation(1).is_ok());
        assert_eq!(game.foundations[1].len(), 2);

        // Invalid foundation index rejected.
        assert_eq!(
            game.move_tableau_to_foundation(0, 4),
            Err(MoveError::InvalidFoundation(4))
        );
    }

    #[test]
    fn foundation_to_tableau_move() {
        let mut game = empty_state();
        game.foundations[0] = vec![
            Card::new(Suit::Hearts, Rank::Ace, true),
            Card::new(Suit::Hearts, Rank::Two, true),
        ];
        game.tableau[0] = vec![Card::new(Suit::Spades, Rank::Three, true)];
        game.tableau[1] = vec![Card::new(Suit::Diamonds, Rank::Three, true)];

        // Cannot move 2♥ onto 3♦ (same color).
        assert_eq!(
            game.move_foundation_to_tableau(0, 1),
            Err(MoveError::InvalidTableauMove)
        );

        // Valid move: 2♥ onto 3♠.
        assert!(game.move_foundation_to_tableau(0, 0).is_ok());
        assert_eq!(game.foundations[0].len(), 1);
        assert_eq!(game.tableau[0].len(), 2);
    }

    #[test]
    fn win_condition_requires_all_four_complete_foundations() {
        let mut game = empty_state();
        assert!(!game.is_won());

        for (idx, suit) in Suit::ALL.iter().enumerate() {
            for rank in Rank::ALL {
                game.foundations[idx].push(Card::new(*suit, rank, true));
            }
        }
        assert!(game.is_won());

        // Missing one card -> not won.
        game.foundations[3].pop();
        assert!(!game.is_won());
    }

    #[test]
    fn auto_move_to_foundation_works_for_waste_and_tableau() {
        let mut game = empty_state();
        game.waste = vec![Card::new(Suit::Hearts, Rank::Ace, true)];
        game.tableau[0] = vec![Card::new(Suit::Hearts, Rank::Two, true)];
        game.tableau[1] = vec![Card::new(Suit::Clubs, Rank::Three, true)];

        // Ace from waste goes to first empty foundation (index 0).
        assert_eq!(game.auto_move_waste_to_foundation(), Ok(0));
        // 2♥ from tableau goes to the matching Hearts foundation (index 0).
        assert_eq!(game.auto_move_tableau_to_foundation(0), Ok(0));
        // 3♣ cannot start an empty foundation.
        assert_eq!(
            game.auto_move_tableau_to_foundation(1),
            Err(MoveError::InvalidFoundationMove)
        );
    }
}
