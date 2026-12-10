// SPDX-License-Identifier: Apache-2.0
//! Talking to the user: menus that show unavailable options with the reason, text and yes/no
//! questions. Every question has a flag, and without a terminal the question is refused with
//! that flag named. On a terminal, menus and text questions open on a screen of their own under
//! the command and the answers so far, menus take the arrow keys, and text between backticks is
//! coloured; `NO_COLOR` turns colours off.

use std::fmt::Display;
use std::io::{BufRead, IsTerminal, StdinLock, Stdout, Write};
use std::path::Path;
use std::str::FromStr;

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::style::{ContentStyle, Stylize};
use crossterm::terminal::{Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};

pub struct MenuOption<T> {
    pub label: String,
    pub value: T,
    /// The reason the option can't be picked here, or `None` when it can.
    pub unavailable: Option<String>,
}

impl<T> MenuOption<T> {
    pub fn available(label: impl Into<String>, value: T) -> Self {
        MenuOption {
            label: label.into(),
            value,
            unavailable: None,
        }
    }

    pub fn unavailable(label: impl Into<String>, value: T, reason: impl Into<String>) -> Self {
        MenuOption {
            label: label.into(),
            value,
            unavailable: Some(reason.into()),
        }
    }
}

/// The colours a line can have, for what plain text and `warn` can't show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Green,
    Cyan,
    Yellow,
    Red,
}

/// The steps a command takes, shown as "This will:" before it asks to continue.
#[derive(Debug, Default)]
pub struct Plan {
    steps: Vec<String>,
    default_no: bool,
}

impl Plan {
    pub fn add_step(&mut self, step: impl Into<String>) {
        self.steps.push(step.into());
    }

    /// Makes Continue default to No, for a plan that is hard to undo.
    pub fn default_to_no(&mut self) {
        self.default_no = true;
    }
}

pub struct Prompt<R = StdinLock<'static>, W = Stdout> {
    input: R,
    output: W,
    interactive: bool,
    /// Stdin is the terminal itself, so a secret can be read with its echo off.
    terminal_input: bool,
    /// Menus and text questions open on a screen of their own: stdin and stdout are both a
    /// terminal that can move the cursor.
    full_screen: bool,
    colour: bool,
    /// The command as typed up to its first flag, such as `ajar setup`, at the top of the screen.
    title: String,
    /// The questions answered on a screen of their own so far, shown under the title.
    answers: Vec<(String, String)>,
}

impl Prompt {
    /// Asks on stdin and stdout. Questions are refused when stdin is not a terminal.
    pub fn terminal() -> Prompt {
        let interactive = std::io::stdin().is_terminal();
        let output_is_terminal = is_capable_terminal(&std::io::stdout());
        let mut args = std::env::args_os().map(|arg| arg.to_string_lossy().into_owned());
        let program = args.next().unwrap_or_default();
        let program = Path::new(&program)
            .file_name()
            .map_or(program.clone(), |name| name.to_string_lossy().into_owned());
        let title = std::iter::once(program)
            .chain(args.take_while(|arg| !arg.starts_with('-')))
            .collect::<Vec<_>>()
            .join(" ");
        Prompt {
            interactive,
            terminal_input: interactive,
            full_screen: interactive && output_is_terminal,
            colour: output_is_terminal && colour_allowed(),
            title,
            answers: Vec::new(),
            input: std::io::stdin().lock(),
            output: std::io::stdout(),
        }
    }
}

impl<R: BufRead, W: Write> Prompt<R, W> {
    pub fn is_interactive(&self) -> bool {
        self.interactive
    }

    pub fn say(&mut self, text: &str) -> Result<(), PromptError> {
        Ok(writeln!(self.output, "{}", with_code(self.colour, text))?)
    }

    /// Says something of less weight, such as "Nothing was changed.", dimmed.
    pub fn note(&mut self, text: &str) -> Result<(), PromptError> {
        let text = paint(self.colour, text, ContentStyle::new().dim());
        Ok(writeln!(self.output, "{text}")?)
    }

    pub fn warn(&mut self, text: &str) -> Result<(), PromptError> {
        let label = paint(self.colour, "warning:", ContentStyle::new().yellow().bold());
        Ok(writeln!(
            self.output,
            "{label} {}",
            with_code(self.colour, text)
        )?)
    }

    pub fn say_coloured(&mut self, colour: Colour, text: &str) -> Result<(), PromptError> {
        let style = match colour {
            Colour::Green => ContentStyle::new().green(),
            Colour::Cyan => ContentStyle::new().cyan(),
            Colour::Yellow => ContentStyle::new().yellow(),
            Colour::Red => ContentStyle::new().red(),
        };
        Ok(writeln!(
            self.output,
            "{}",
            paint(self.colour, text, style)
        )?)
    }

    /// Shows every option and returns the value picked. On a terminal the arrow keys move
    /// over the available options, and unavailable ones are dimmed with the reason. Otherwise
    /// the options are numbered, and picking an unavailable one repeats its reason.
    pub fn choose<'a, T>(
        &mut self,
        question: &str,
        flag: &str,
        options: &'a [MenuOption<T>],
    ) -> Result<&'a T, PromptError> {
        self.choose_explained(question, None, flag, options)
    }

    /// `choose`, with an explanation above the question, wrapped to the terminal up to 80
    /// columns. The answer is folded without it, so it shows only while choosing.
    pub fn choose_explained<'a, T>(
        &mut self,
        question: &str,
        explanation: Option<&str>,
        flag: &str,
        options: &'a [MenuOption<T>],
    ) -> Result<&'a T, PromptError> {
        if options.iter().all(|option| option.unavailable.is_some()) {
            let reasons: Vec<String> = options
                .iter()
                .filter_map(|option| {
                    Some(format!(
                        "{}: {}",
                        option.label,
                        option.unavailable.as_ref()?
                    ))
                })
                .collect();
            return Err(PromptError::NothingAvailable {
                question: question.to_owned(),
                reasons: reasons.join("; "),
            });
        }
        self.refuse_without_terminal(question, flag)?;
        if self.full_screen {
            let picked = &options[self.choose_on_screen(question, explanation, options)?];
            self.fold(question, &picked.label)?;
            return Ok(&picked.value);
        }
        writeln!(self.output)?;
        if let Some(explanation) = explanation {
            for line in wrap(explanation, text_width()) {
                self.say(&line)?;
            }
            writeln!(self.output)?;
        }
        self.say(&paint(self.colour, question, ContentStyle::new().bold()))?;
        for (number, option) in (1..).zip(options) {
            let prefix = format!("  {number}) ");
            let Some(reason) = &option.unavailable else {
                self.say(&format!("{prefix}{}", option.label))?;
                continue;
            };
            for line in unavailable_lines(&prefix, &option.label, reason, text_width()) {
                self.say(&paint(self.colour, &line, ContentStyle::new().dim()))?;
            }
        }
        loop {
            let answer = self.read_answer(&format!("Choose 1-{}: ", options.len()), question)?;
            let picked = answer
                .parse::<usize>()
                .ok()
                .and_then(|number| options.get(number.checked_sub(1)?));
            match picked {
                Some(MenuOption {
                    unavailable: None,
                    value,
                    ..
                }) => return Ok(value),
                Some(MenuOption {
                    unavailable: Some(reason),
                    label,
                    ..
                }) => self.say(&format!("{label} is not available: {reason}"))?,
                None => self.say(&format!("{answer:?} is not one of the options"))?,
            }
        }
    }

    /// The menu on a screen of its own, drawn from the top after every key and resize, so long
    /// lines wrap and a resized window draws it again. Returns the index picked.
    fn choose_on_screen<T>(
        &mut self,
        question: &str,
        explanation: Option<&str>,
        options: &[MenuOption<T>],
    ) -> Result<usize, PromptError> {
        let hint = paint(
            self.colour,
            "↑/↓ move · Enter choose · Esc stop",
            ContentStyle::new().dim(),
        );
        let mut cursor = options
            .iter()
            .position(|option| option.unavailable.is_none());
        let _screen = FullScreen::enter()?;
        loop {
            self.draw_top(question, explanation)?;
            for (index, option) in options.iter().enumerate() {
                if let Some(reason) = &option.unavailable {
                    for line in unavailable_lines("  ", &option.label, reason, text_width()) {
                        let line = paint(self.colour, &line, ContentStyle::new().dim());
                        write!(self.output, "{line}\r\n")?;
                    }
                    continue;
                }
                let line = if cursor == Some(index) {
                    let line = format!("> {}", option.label);
                    paint(self.colour, &line, ContentStyle::new().cyan().bold())
                } else {
                    format!("  {}", option.label)
                };
                write!(self.output, "{line}\r\n")?;
            }
            write!(self.output, "\r\n{hint}")?;
            self.output.flush()?;
            let Event::Key(key) = crossterm::event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Esc => return Err(PromptError::Stopped(question.to_owned())),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(PromptError::Stopped(question.to_owned()))
                }
                KeyCode::Enter => {
                    if let Some(index) = cursor {
                        return Ok(index);
                    }
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    cursor = cursor.map(|from| step(options, from, false))
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    cursor = cursor.map(|from| step(options, from, true))
                }
                _ => {}
            }
        }
    }

    /// Asks for text. An empty answer gives `default`, or asks again when there is none.
    pub fn ask(
        &mut self,
        question: &str,
        flag: &str,
        default: Option<&str>,
    ) -> Result<String, PromptError> {
        self.ask_checked(question, flag, default, false, |answer| {
            Ok(answer.to_owned())
        })
    }

    /// Asks for a secret, such as a key pasted from a password manager. What is typed never
    /// shows: a dot per character on a screen of its own, nothing otherwise, and the answer
    /// is folded as `(hidden)`.
    pub fn ask_secret(&mut self, question: &str, flag: &str) -> Result<String, PromptError> {
        self.ask_checked(question, flag, None, true, |answer| Ok(answer.to_owned()))
    }

    /// Asks for text until `check` takes the answer, showing why it doesn't under the question.
    /// Only the answer taken is folded.
    fn ask_checked<T>(
        &mut self,
        question: &str,
        flag: &str,
        default: Option<&str>,
        hidden: bool,
        mut check: impl FnMut(&str) -> Result<T, String>,
    ) -> Result<T, PromptError> {
        self.refuse_without_terminal(question, flag)?;
        if self.full_screen {
            let (answer, value) = self.ask_on_screen(question, default, hidden, &mut check)?;
            let folded = if hidden { "(hidden)" } else { answer.as_str() };
            self.fold(question, folded)?;
            return Ok(value);
        }
        writeln!(self.output)?;
        let bold = paint(self.colour, question, ContentStyle::new().bold());
        let shown = match default {
            Some(default) => format!("{bold} [{default}]: "),
            None => format!("{bold}: "),
        };
        loop {
            let typed = if hidden {
                self.read_hidden(&shown, question)?
            } else {
                self.read_answer(&shown, question)?
            };
            let answer = if !typed.is_empty() {
                typed
            } else if let Some(default) = default {
                default.to_owned()
            } else {
                self.say("an answer is needed")?;
                continue;
            };
            match check(&answer) {
                Ok(value) => return Ok(value),
                Err(problem) => self.warn(&problem)?,
            }
        }
    }

    /// A text question on a screen of its own. Typing and Backspace edit the answer; the
    /// terminal draws nothing itself in raw mode, so the line is drawn again after every key.
    fn ask_on_screen<T>(
        &mut self,
        question: &str,
        default: Option<&str>,
        hidden: bool,
        check: &mut impl FnMut(&str) -> Result<T, String>,
    ) -> Result<(String, T), PromptError> {
        let hint = match default {
            Some(default) => format!("Enter keeps {default} · Esc stop"),
            None => "Enter accept · Esc stop".to_owned(),
        };
        let hint = paint(self.colour, &hint, ContentStyle::new().dim());
        let mut typed = String::new();
        let mut problem: Option<String> = None;
        let _screen = FullScreen::enter()?;
        loop {
            self.draw_top(question, None)?;
            write!(self.output, "{hint}\r\n\r\n")?;
            if let Some(problem) = &problem {
                let problem = paint(self.colour, problem, ContentStyle::new().yellow());
                write!(self.output, "{problem}\r\n")?;
            }
            if hidden {
                write!(self.output, "> {}", "•".repeat(typed.chars().count()))?;
            } else {
                write!(self.output, "> {typed}")?;
            }
            crossterm::queue!(self.output, Show)?;
            self.output.flush()?;
            let Event::Key(key) = crossterm::event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let control = key.modifiers.contains(KeyModifiers::CONTROL);
            match key.code {
                KeyCode::Esc => return Err(PromptError::Stopped(question.to_owned())),
                KeyCode::Char('c') if control => {
                    return Err(PromptError::Stopped(question.to_owned()))
                }
                KeyCode::Enter => {
                    let answer = if !typed.trim().is_empty() {
                        typed.trim().to_owned()
                    } else if let Some(default) = default {
                        default.to_owned()
                    } else {
                        problem = Some("an answer is needed".to_owned());
                        continue;
                    };
                    match check(&answer) {
                        Ok(value) => return Ok((answer, value)),
                        Err(e) => problem = Some(e),
                    }
                }
                KeyCode::Backspace => {
                    typed.pop();
                }
                KeyCode::Char(c) if !control => typed.push(c),
                _ => {}
            }
        }
    }

    /// Clears the screen and draws the command, the answers so far and the question.
    fn draw_top(&mut self, question: &str, explanation: Option<&str>) -> Result<(), PromptError> {
        crossterm::queue!(self.output, MoveTo(0, 0), Clear(ClearType::All))?;
        let title = paint(self.colour, &self.title, ContentStyle::new().bold());
        write!(self.output, "{title}\r\n\r\n")?;
        for (asked, answer) in &self.answers {
            let asked = paint(self.colour, asked, ContentStyle::new().dim());
            let answer = paint(self.colour, answer, ContentStyle::new().cyan());
            write!(self.output, "  {asked} {answer}\r\n")?;
        }
        if !self.answers.is_empty() {
            write!(self.output, "\r\n")?;
        }
        if let Some(explanation) = explanation {
            for line in wrap(explanation, text_width()) {
                write!(self.output, "{line}\r\n")?;
            }
            write!(self.output, "\r\n")?;
        }
        let question = paint(self.colour, question, ContentStyle::new().bold());
        write!(self.output, "{question}\r\n\r\n")?;
        Ok(())
    }

    /// Back on the normal screen: the question and its answer on one line, which the next
    /// screen also shows. The answers stay together as one block under a blank line.
    fn fold(&mut self, question: &str, answer: &str) -> Result<(), PromptError> {
        if self.answers.is_empty() {
            writeln!(self.output)?;
        }
        let shown_question = paint(self.colour, question, ContentStyle::new().bold());
        let shown_answer = paint(self.colour, answer, ContentStyle::new().cyan());
        writeln!(self.output, "{shown_question} {shown_answer}")?;
        self.answers.push((question.to_owned(), answer.to_owned()));
        Ok(())
    }

    /// Asks for text until it parses as `T`, saying why each answer that doesn't is wrong.
    pub fn ask_parsed<T>(
        &mut self,
        question: &str,
        flag: &str,
        default: Option<&str>,
    ) -> Result<T, PromptError>
    where
        T: FromStr,
        T::Err: Display,
    {
        self.ask_checked(question, flag, default, false, |answer| {
            answer.parse().map_err(|e: T::Err| e.to_string())
        })
    }

    pub fn ask_yes_no(
        &mut self,
        question: &str,
        flag: &str,
        default: bool,
    ) -> Result<bool, PromptError> {
        self.refuse_without_terminal(question, flag)?;
        let bold = paint(self.colour, question, ContentStyle::new().bold());
        let shown = format!("{bold} [{}] ", if default { "Y/n" } else { "y/N" });
        loop {
            match self
                .read_answer(&shown, question)?
                .to_ascii_lowercase()
                .as_str()
            {
                "" => return Ok(default),
                "y" | "yes" => return Ok(true),
                "n" | "no" => return Ok(false),
                _ => self.say("answer y or n")?,
            }
        }
    }

    /// Shows `plan` and asks to continue. With `yes` the plan is shown and accepted.
    pub fn confirm(&mut self, plan: &Plan, yes: bool) -> Result<bool, PromptError> {
        writeln!(self.output)?;
        self.say(&paint(
            self.colour,
            "This will:",
            ContentStyle::new().bold(),
        ))?;
        for step in &plan.steps {
            self.say(&format!("  - {step}"))?;
        }
        let go = yes || self.ask_yes_no("Continue?", "--yes", !plan.default_no)?;
        writeln!(self.output)?;
        Ok(go)
    }

    fn refuse_without_terminal(&self, question: &str, flag: &str) -> Result<(), PromptError> {
        if self.interactive {
            return Ok(());
        }
        Err(PromptError::NoTerminal {
            question: question.to_owned(),
            flag: flag.to_owned(),
        })
    }

    fn read_answer(&mut self, shown: &str, question: &str) -> Result<String, PromptError> {
        write!(self.output, "{shown}")?;
        self.output.flush()?;
        let mut line = String::new();
        if self.input.read_line(&mut line)? == 0 {
            return Err(PromptError::Closed(question.to_owned()));
        }
        Ok(line.trim().to_owned())
    }

    /// `read_answer` with the terminal's echo off: the keys are read one by one in raw mode,
    /// so nothing typed or pasted shows.
    fn read_hidden(&mut self, shown: &str, question: &str) -> Result<String, PromptError> {
        if !self.terminal_input {
            return self.read_answer(shown, question);
        }
        write!(self.output, "{shown}")?;
        self.output.flush()?;
        crossterm::terminal::enable_raw_mode()?;
        let typed = read_keys(question);
        crossterm::terminal::disable_raw_mode()?;
        writeln!(self.output)?;
        typed
    }
}

/// Keys up to Enter, in raw mode. Backspace takes the last one back; Esc and Ctrl-C stop.
fn read_keys(question: &str) -> Result<String, PromptError> {
    let mut typed = String::new();
    loop {
        let Event::Key(key) = crossterm::event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Enter => return Ok(typed.trim().to_owned()),
            KeyCode::Esc => return Err(PromptError::Stopped(question.to_owned())),
            KeyCode::Char('c') if control => return Err(PromptError::Stopped(question.to_owned())),
            KeyCode::Backspace => {
                typed.pop();
            }
            KeyCode::Char(c) if !control => typed.push(c),
            _ => {}
        }
    }
}

/// Prints `error: {text}` on stderr, in red on a terminal.
pub fn print_error(text: &str) {
    let colour = is_capable_terminal(&std::io::stderr()) && colour_allowed();
    let label = paint(colour, "error:", ContentStyle::new().red().bold());
    eprintln!("{label} {}", with_code(colour, text));
}

/// The width text wraps at: the terminal's, up to 80 columns.
fn text_width() -> usize {
    crossterm::terminal::size()
        .map_or(80, |(columns, _)| usize::from(columns))
        .min(80)
}

/// `text` in lines of at most `width` characters, broken between words. A longer word gets
/// a line of its own.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// An unavailable option: the reason after the label, or on the next line and further in
/// when one line would be longer than `width`.
fn unavailable_lines(prefix: &str, label: &str, reason: &str, width: usize) -> Vec<String> {
    let line = format!("{prefix}{label} (not available: {reason})");
    if line.chars().count() <= width {
        return vec![line];
    }
    let indent = " ".repeat(prefix.chars().count() + 4);
    vec![
        format!("{prefix}{label}"),
        format!("{indent}not available: {reason}"),
    ]
}

/// The nearest available option above or below `from`, or `from` when there is none.
fn step<T>(options: &[MenuOption<T>], from: usize, down: bool) -> usize {
    let available = |index: &usize| options[*index].unavailable.is_none();
    let next = if down {
        (from + 1..options.len()).find(available)
    } else {
        (0..from).rev().find(available)
    };
    next.unwrap_or(from)
}

/// The terminal's second screen in raw mode, so keys arrive one by one, while a question is open.
/// Dropping it gives back the screen and the terminal as they were, also when the question ends
/// in an error.
struct FullScreen;

impl FullScreen {
    fn enter() -> Result<FullScreen, PromptError> {
        crossterm::terminal::enable_raw_mode()?;
        let screen = FullScreen;
        crossterm::execute!(std::io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(screen)
    }
}

impl Drop for FullScreen {
    fn drop(&mut self) {
        let _ = crossterm::execute!(std::io::stdout(), Show, LeaveAlternateScreen);
        let _ = crossterm::terminal::disable_raw_mode();
    }
}

fn is_capable_terminal(stream: &impl IsTerminal) -> bool {
    stream.is_terminal() && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
}

fn colour_allowed() -> bool {
    std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
}

fn paint(colour: bool, text: &str, style: ContentStyle) -> String {
    if colour {
        style.apply(text).to_string()
    } else {
        text.to_owned()
    }
}

/// Colours the text between backticks, such as a command to run, and drops the backticks.
/// Without colour, or with an odd number of backticks, the text stays as it is.
fn with_code(colour: bool, text: &str) -> String {
    if !colour || !text.matches('`').count().is_multiple_of(2) {
        return text.to_owned();
    }
    text.split('`')
        .enumerate()
        .map(|(index, part)| match index % 2 {
            1 => paint(colour, part, ContentStyle::new().cyan()),
            _ => part.to_owned(),
        })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum PromptError {
    #[error("no terminal to ask {question:?}: pass {flag}")]
    NoTerminal { question: String, flag: String },
    #[error("nothing can be chosen for {question:?}: {reasons}")]
    NothingAvailable { question: String, reasons: String },
    #[error("input ended before {0:?} was answered")]
    Closed(String),
    #[error("stopped at {0:?}")]
    Stopped(String),
    #[error("talking to the terminal")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn answering(input: &str) -> Prompt<Cursor<Vec<u8>>, Vec<u8>> {
        Prompt {
            input: Cursor::new(input.as_bytes().to_vec()),
            output: Vec::new(),
            interactive: true,
            terminal_input: false,
            full_screen: false,
            title: String::new(),
            answers: Vec::new(),
            colour: false,
        }
    }

    fn shown(prompt: &Prompt<Cursor<Vec<u8>>, Vec<u8>>) -> String {
        String::from_utf8(prompt.output.clone()).unwrap()
    }

    fn folders() -> [MenuOption<&'static str>; 3] {
        [
            MenuOption::available("/opt/ajar-connectors", "opt"),
            MenuOption::unavailable("~/.ajar-connectors", "home", "running as root"),
            MenuOption::available("another folder", "other"),
        ]
    }

    #[test]
    fn a_secret_is_returned_and_never_shown() {
        let mut prompt = answering("\nkey-pasted-from-a-manager\n");
        let secret = prompt.ask_secret("S3 secret key", "--secret-file").unwrap();
        assert_eq!(secret, "key-pasted-from-a-manager");
        let shown = shown(&prompt);
        assert!(shown.contains("an answer is needed"), "{shown}");
        assert!(!shown.contains("key-pasted"), "{shown}");
    }

    #[test]
    fn a_long_reason_goes_under_its_option() {
        assert_eq!(
            unavailable_lines("  ", "S3", "needs the image", 40),
            ["  S3 (not available: needs the image)"]
        );
        assert_eq!(
            unavailable_lines(
                "  ",
                "S3",
                "needs the image ghcr.io/promaka/ajar-backup",
                40
            ),
            [
                "  S3",
                "      not available: needs the image ghcr.io/promaka/ajar-backup"
            ]
        );
    }

    #[test]
    fn text_wraps_between_words() {
        assert_eq!(
            wrap("Core stores events in its database", 16),
            ["Core stores", "events in its", "database"]
        );
        assert_eq!(wrap("a verylongword b", 4), ["a", "verylongword", "b"]);
    }

    #[test]
    fn explanation_shows_above_the_question() {
        let mut prompt = answering("1\n");
        let options = folders();
        let explanation = "Connectors keep their state here.";
        prompt
            .choose_explained("Where?", Some(explanation), "--dir", &options)
            .unwrap();
        let shown = shown(&prompt);
        let explained = shown.find(explanation).unwrap();
        let question = shown.find("Where?").unwrap();
        let first_option = shown.find("1) /opt/ajar-connectors").unwrap();
        assert!(explained < question && question < first_option, "{shown}");
    }

    #[test]
    fn menu_shows_unavailable_options_and_repeats_the_reason_when_picked() {
        let mut prompt = answering("2\n7\n3\n");
        let options = folders();
        let picked = prompt.choose("Where?", "--dir", &options).unwrap();
        assert_eq!(*picked, "other");
        let shown = shown(&prompt);
        assert!(
            shown.contains("2) ~/.ajar-connectors (not available: running as root)"),
            "{shown}"
        );
        assert!(
            shown.contains("~/.ajar-connectors is not available: running as root"),
            "{shown}"
        );
        assert!(shown.contains("\"7\" is not one of the options"), "{shown}");
    }

    #[test]
    fn arrows_skip_unavailable_options_and_stop_at_the_ends() {
        let options = folders();
        assert_eq!(step(&options, 0, true), 2);
        assert_eq!(step(&options, 2, false), 0);
        assert_eq!(step(&options, 2, true), 2);
        assert_eq!(step(&options, 0, false), 0);
    }

    #[test]
    fn backticks_are_coloured_only_when_they_pair_up() {
        let coloured = with_code(true, "run `ajar start` first");
        assert!(!coloured.contains('`'), "{coloured:?}");
        assert!(
            coloured.contains("ajar start") && coloured.contains('\x1b'),
            "{coloured:?}"
        );
        assert_eq!(with_code(true, "it's `odd"), "it's `odd");
    }

    #[test]
    fn menu_with_nothing_available_says_why_instead_of_asking() {
        let options = [
            MenuOption::unavailable("Docker", (), "docker is not installed"),
            MenuOption::unavailable("Podman", (), "podman is not installed"),
        ];
        let err = answering("1\n")
            .choose("What runs Core?", "--runtime", &options)
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "nothing can be chosen for \"What runs Core?\": Docker: docker is not installed; \
             Podman: podman is not installed"
        );
    }

    #[test]
    fn question_without_terminal_names_the_flag() {
        let mut prompt = answering("1\n");
        prompt.interactive = false;
        let err = prompt.choose("Where?", "--dir", &folders()).unwrap_err();
        assert_eq!(err.to_string(), "no terminal to ask \"Where?\": pass --dir");
    }

    #[test]
    fn empty_answer_takes_the_default() {
        let mut prompt = answering("\n\n");
        assert_eq!(
            prompt.ask("Name", "--name", Some("radar-1")).unwrap(),
            "radar-1"
        );
        assert!(!prompt.ask_yes_no("Delete it?", "--delete", false).unwrap());
    }

    #[test]
    fn answer_that_does_not_parse_is_asked_again() {
        let mut prompt = answering("fast\n9600\n");
        let baud: u32 = prompt.ask_parsed("Baud rate", "--baud", None).unwrap();
        assert_eq!(baud, 9600);
        assert!(
            shown(&prompt).contains("invalid digit"),
            "{}",
            shown(&prompt)
        );
    }

    #[test]
    fn ended_input_is_an_error() {
        let mut prompt = answering("");
        let err = prompt.ask("Name", "--name", None).unwrap_err();
        assert!(matches!(err, PromptError::Closed(_)), "{err}");
    }

    #[test]
    fn plan_is_shown_and_yes_skips_the_question() {
        let mut plan = Plan::default();
        plan.add_step("create /opt/ajar-connectors");
        let mut prompt = answering("");
        prompt.interactive = false;
        assert!(prompt.confirm(&plan, true).unwrap());
        assert_eq!(
            shown(&prompt),
            "\nThis will:\n  - create /opt/ajar-connectors\n\n"
        );

        let mut prompt = answering("n\n");
        assert!(!prompt.confirm(&plan, false).unwrap());
    }

    #[test]
    fn enter_stops_a_plan_that_defaults_to_no() {
        let mut plan = Plan::default();
        plan.add_step("change what connectors depend on");
        plan.default_to_no();
        let mut prompt = answering("\n");
        assert!(!prompt.confirm(&plan, false).unwrap());
        assert!(shown(&prompt).contains("[y/N]"), "{}", shown(&prompt));
    }
}
