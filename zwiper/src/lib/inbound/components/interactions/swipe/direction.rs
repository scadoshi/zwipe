//! Swipe direction enum.

/// The four cardinal directions a swipe can resolve to.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(missing_docs, reason = "the variants are the direction names")]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl From<components::swipe_stack::Swipe> for Direction {
    fn from(swipe: components::swipe_stack::Swipe) -> Self {
        use components::swipe_stack::Swipe;
        match swipe {
            Swipe::Left => Self::Left,
            Swipe::Right => Self::Right,
            Swipe::Up => Self::Up,
            Swipe::Down => Self::Down,
        }
    }
}

impl From<Direction> for components::swipe_stack::Swipe {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Left => Self::Left,
            Direction::Right => Self::Right,
            Direction::Up => Self::Up,
            Direction::Down => Self::Down,
        }
    }
}

impl From<zwipe_ui::stack::Direction> for Direction {
    fn from(direction: zwipe_ui::stack::Direction) -> Self {
        use zwipe_ui::stack::Direction as Model;
        match direction {
            Model::Left => Self::Left,
            Model::Right => Self::Right,
            Model::Up => Self::Up,
        }
    }
}

impl Direction {
    /// Converts the direction to a signed integer (-1 for Left/Up, 1 for Right/Down).
    pub fn as_i32(&self) -> i32 {
        match self {
            Direction::Left | Direction::Up => -1,
            Direction::Right | Direction::Down => 1,
        }
    }
}

impl std::fmt::Display for Direction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Self::Left => write!(f, "Left"),
            Self::Right => write!(f, "Right"),
            Self::Up => write!(f, "Up"),
            Self::Down => write!(f, "Down"),
        }
    }
}
