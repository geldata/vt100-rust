/// A parser for terminal output which produces an in-memory representation of
/// the terminal contents.
pub struct Parser<CB: crate::callbacks::Callbacks = ()> {
    parser: vte::Parser,
    screen: crate::perform::WrappedScreen<CB>,
}

#[derive(Clone, Copy, Debug)]
pub struct ParserBuilder<CB: crate::callbacks::Callbacks = ()> {
    rows: u16,
    cols: u16,
    scrollback: usize,
    history: usize,
    callbacks: CB,
}

impl ParserBuilder<()> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            rows: 80,
            cols: 24,
            scrollback: 0,
            history: 0,
            callbacks: (),
        }
    }

    pub fn size(&self, rows: u16, cols: u16) -> Self {
        Self {
            rows,
            cols,
            scrollback: self.scrollback,
            history: self.history,
            callbacks: self.callbacks,
        }
    }

    pub fn scrollback(&self, size: usize) -> Self {
        Self {
            rows: self.rows,
            cols: self.cols,
            scrollback: size,
            history: self.history,
            callbacks: self.callbacks,
        }
    }

    pub fn history(&self, size: usize) -> Self {
        Self {
            rows: self.rows,
            cols: self.cols,
            scrollback: self.scrollback,
            history: size,
            callbacks: self.callbacks,
        }
    }

    pub fn callbacks<CB: crate::callbacks::Callbacks>(
        &self,
        callbacks: CB,
    ) -> ParserBuilder<CB> {
        ParserBuilder {
            rows: self.rows,
            cols: self.cols,
            scrollback: self.scrollback,
            history: self.history,
            callbacks,
        }
    }
}

impl Default for ParserBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl<CB: crate::callbacks::Callbacks> ParserBuilder<CB> {
    pub fn build(self) -> Parser<CB> {
        Parser {
            parser: vte::Parser::new(),
            screen: crate::perform::WrappedScreen::new(
                self.rows,
                self.cols,
                self.scrollback,
                self.history,
                self.callbacks,
            ),
        }
    }
}

impl Parser<()> {
    /// Creates a new terminal parser of the given size and with the given
    /// amount of scrollback.
    #[must_use]
    pub fn new(rows: u16, cols: u16, scrollback_len: usize) -> Self {
        Self::builder()
            .size(rows, cols)
            .scrollback(scrollback_len)
            .build()
    }

    /// Create a new parser builder with default settings.
    #[must_use]
    pub fn builder() -> ParserBuilder<()> {
        ParserBuilder::new()
    }
}

impl<CB: crate::callbacks::Callbacks> Parser<CB> {
    /// Creates a new terminal parser of the given size and with the given
    /// amount of scrollback. Terminal events will be reported via method
    /// calls on the provided [`Callbacks`](crate::callbacks::Callbacks)
    /// implementation.
    pub fn new_with_callbacks(
        rows: u16,
        cols: u16,
        scrollback_len: usize,
        callbacks: CB,
    ) -> Self {
        Self {
            parser: vte::Parser::new(),
            screen: crate::perform::WrappedScreen::new(
                rows,
                cols,
                scrollback_len,
                0,
                callbacks,
            ),
        }
    }

    /// Processes the contents of the given byte string, and updates the
    /// in-memory terminal state.
    pub fn process(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.screen, bytes);
    }

    /// Returns a reference to a [`Screen`](crate::Screen) object containing
    /// the terminal state.
    #[must_use]
    pub fn screen(&self) -> &crate::Screen {
        &self.screen.screen
    }

    /// Returns a mutable reference to a [`Screen`](crate::Screen) object
    /// containing the terminal state.
    #[must_use]
    pub fn screen_mut(&mut self) -> &mut crate::Screen {
        &mut self.screen.screen
    }

    /// Returns a reference to the [`Callbacks`](crate::callbacks::Callbacks)
    /// state object passed into the constructor.
    pub fn callbacks(&self) -> &CB {
        &self.screen.callbacks
    }

    /// Returns a mutable reference to the
    /// [`Callbacks`](crate::callbacks::Callbacks) state object passed into
    /// the constructor.
    pub fn callbacks_mut(&mut self) -> &mut CB {
        &mut self.screen.callbacks
    }
}

impl Default for Parser<()> {
    /// Returns a parser with dimensions 80x24 and no scrollback.
    fn default() -> Self {
        Self::new(24, 80, 0)
    }
}

impl<CB: crate::callbacks::Callbacks> std::io::Write for Parser<CB> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.process(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
