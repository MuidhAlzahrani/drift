/* The wizard: its state and what each key does. */

use super::*;

impl Wizard {
    pub(super) fn new(tools: &[(&'static str, Option<String>)]) -> Wizard {
        let mut wizard = Wizard {
            step: Step::Welcome,
            history: Vec::new(),
            cursor: 0,
            input: Input::default(),
            error: None,
            answers: Answers::default(),
            tools: tools.to_vec(),
            auth: Auth::Idle,
            busy: None,
            pending: None,
        };
        wizard.enter(Step::Welcome);
        wizard
    }

    pub(super) fn accent(&self) -> Color {
        let index = if self.step == Step::Accent {
            self.cursor
        } else {
            self.answers.accent
        };
        ACCENTS[index.min(ACCENTS.len() - 1)].1
    }

    pub(super) fn cursor_for(&self, step: Step) -> usize {
        match step {
            Step::Accent => self.answers.accent,
            Step::Session => usize::from(!self.answers.restore),
            Step::AudioMode => usize::from(self.answers.download),
            Step::Cookies => self.answers.cookies,
            Step::Scrobbler => {
                usize::from(self.answers.lastfm) + 2 * usize::from(self.answers.listenbrainz)
            }
            Step::Discord => usize::from(!self.answers.discord),
            _ => 0,
        }
    }

    pub(super) fn load_input(&mut self) {
        let text = match self.step {
            Step::Volume if self.answers.volume != DEFAULT_VOLUME => {
                self.answers.volume.to_string()
            }
            Step::DownloadDir => self.answers.download_dir.clone(),
            Step::LastfmKey => self.answers.api_key.clone(),
            Step::LastfmSecret => self.answers.api_secret.clone(),
            Step::ListenbrainzToken => self.answers.lb_token.clone(),
            Step::DiscordId => self.answers.client_id.clone(),
            _ => String::new(),
        };
        self.input = Input::new(&text);
    }

    pub(super) fn enter(&mut self, step: Step) {
        self.step = step;
        self.error = None;
        self.cursor = self.cursor_for(step);
        if step.is_text() {
            self.load_input();
        }
        if step == Step::LastfmAuth {
            self.start(Task::Begin);
        }
    }

    pub(super) fn start(&mut self, task: Task) {
        self.busy = Some(match task {
            Task::Begin => "Contacting Last.fm...",
            Task::Finish => "Finishing the sign-in...",
        });
        self.pending = Some(task);
    }

    pub(super) fn after_lastfm(&self) -> Step {
        if self.answers.listenbrainz {
            Step::ListenbrainzToken
        } else {
            Step::Discord
        }
    }

    pub(super) fn go(&mut self, step: Step) {
        self.history.push(self.step);
        self.enter(step);
    }

    pub(super) fn replace(&mut self, step: Step) {
        self.enter(step);
    }

    pub(super) fn back(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.enter(previous);
        }
    }

    pub(super) fn shift(&mut self, by: isize) {
        let count = choices(self.step).len();
        if count == 0 {
            return;
        }
        self.cursor = (self.cursor as isize + by).rem_euclid(count as isize) as usize;
    }

    pub(super) fn open_link(&self) {
        if let Auth::Waiting { ticket, .. } = &self.auth {
            let _ = sys::open_url(ticket.url());
        }
    }

    pub(super) fn run_task(&mut self, task: Task) {
        let config = self.answers.lastfm_config();
        match task {
            Task::Begin => {
                self.auth = match lastfm::begin_login(&config) {
                    Ok(ticket) => Auth::Waiting { ticket, note: None },
                    Err(e) => Auth::Failed(format!("{e:#}")),
                };
            }
            Task::Finish => {
                if let Auth::Waiting { ticket, .. } = std::mem::replace(&mut self.auth, Auth::Idle)
                {
                    match lastfm::finish_login(&config, &ticket) {
                        Ok(user) => {
                            self.answers.lastfm_user = Some(user);
                            self.replace(self.after_lastfm());
                        }
                        Err(e) => {
                            self.auth = Auth::Waiting {
                                ticket,
                                note: Some(format!("{e:#}")),
                            };
                        }
                    }
                }
            }
        }
        self.busy = None;
    }

    pub(super) fn on_key(&mut self, key: KeyEvent) -> Option<Outcome> {
        if key.kind == KeyEventKind::Release {
            return None;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return Some(Outcome::Quit);
        }
        if self.busy.is_some() {
            return None;
        }
        self.error = None;
        match key.code {
            KeyCode::Esc => {
                if self.history.is_empty() {
                    return Some(Outcome::Skipped);
                }
                self.back();
                return None;
            }
            KeyCode::Enter => return self.confirm(),
            _ => {}
        }
        if self.step.is_text() {
            self.on_text_key(key);
            return None;
        }
        match key.code {
            KeyCode::Char('j') | KeyCode::Down | KeyCode::Tab => self.shift(1),
            KeyCode::Char('k') | KeyCode::Up | KeyCode::BackTab => self.shift(-1),
            KeyCode::Char('g') | KeyCode::Home => self.cursor = 0,
            KeyCode::Char('G') | KeyCode::End => {
                self.cursor = choices(self.step).len().saturating_sub(1)
            }
            KeyCode::Char('h') | KeyCode::Left => self.back(),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Char(' ') => return self.confirm(),
            KeyCode::Char('o') if self.step == Step::LastfmAuth => self.open_link(),
            _ => {}
        }
        None
    }

    pub(super) fn on_text_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char('a') if ctrl && !alt => self.input.home(),
            KeyCode::Char('e') if ctrl && !alt => self.input.end(),
            KeyCode::Char('u') if ctrl && !alt => self.input.clear(),
            KeyCode::Char(c) if !ctrl || alt => self.input.insert(c),
            KeyCode::Backspace => self.input.backspace(),
            KeyCode::Delete => self.input.delete(),
            KeyCode::Left => self.input.left(),
            KeyCode::Right => self.input.right(),
            KeyCode::Home => self.input.home(),
            KeyCode::End => self.input.end(),
            _ => {}
        }
    }

    pub(super) fn required(&mut self, message: &str) -> Option<String> {
        let text = self.input.value().trim().to_string();
        if text.is_empty() {
            self.error = Some(message.to_string());
            None
        } else {
            Some(text)
        }
    }

    pub(super) fn confirm(&mut self) -> Option<Outcome> {
        match self.step {
            Step::Welcome => {
                if self.cursor == 0 {
                    self.go(Step::Requirements);
                } else {
                    return Some(Outcome::Skipped);
                }
            }
            Step::Requirements => self.go(Step::Accent),
            Step::Accent => {
                self.answers.accent = self.cursor;
                self.go(Step::Volume);
            }
            Step::Volume => {
                let raw = self.input.value();
                let text = raw.trim();
                if text.is_empty() {
                    self.answers.volume = DEFAULT_VOLUME;
                    self.go(Step::Session);
                } else {
                    match text.parse::<u8>() {
                        Ok(volume) if volume <= 100 => {
                            self.answers.volume = volume;
                            self.go(Step::Session);
                        }
                        _ => self.error = Some("Enter a number from 0 to 100.".into()),
                    }
                }
            }
            Step::Session => {
                self.answers.restore = self.cursor == 0;
                self.go(Step::AudioMode);
            }
            Step::AudioMode => {
                self.answers.download = self.cursor == 1;
                self.go(Step::DownloadDir);
            }
            Step::DownloadDir => {
                let text = self.input.value().trim().to_string();
                let probe = Audio {
                    download_dir: if text.is_empty() {
                        DEFAULT_DIR.to_string()
                    } else {
                        text.clone()
                    },
                    ..Audio::default()
                };
                match probe.download_directory() {
                    Ok(_) => {
                        self.answers.download_dir = text;
                        self.go(Step::Cookies);
                    }
                    Err(message) => self.error = Some(message),
                }
            }
            Step::Cookies => {
                self.answers.cookies = self.cursor;
                self.go(Step::Scrobbler);
            }
            Step::Scrobbler => {
                self.answers.lastfm = matches!(self.cursor, 1 | 3);
                self.answers.listenbrainz = matches!(self.cursor, 2 | 3);
                self.go(if self.answers.lastfm {
                    Step::LastfmKey
                } else {
                    self.after_lastfm()
                });
            }
            Step::LastfmKey => {
                if let Some(text) = self.required("Paste the API key from Last.fm.") {
                    self.answers.api_key = text;
                    self.go(Step::LastfmSecret);
                }
            }
            Step::LastfmSecret => {
                if let Some(text) = self.required("Paste the shared secret from Last.fm.") {
                    self.answers.api_secret = text;
                    self.go(Step::LastfmLogin);
                }
            }
            Step::LastfmLogin => {
                if self.cursor == 0 {
                    self.go(Step::LastfmAuth);
                } else {
                    self.go(self.after_lastfm());
                }
            }
            Step::LastfmAuth => {
                if matches!(self.auth, Auth::Waiting { .. }) {
                    self.start(Task::Finish);
                } else if matches!(self.auth, Auth::Failed(_)) {
                    self.auth = Auth::Idle;
                    self.start(Task::Begin);
                }
            }
            Step::ListenbrainzToken => {
                if let Some(text) = self.required("Paste the user token from ListenBrainz.") {
                    self.answers.lb_token = text;
                    self.go(Step::Discord);
                }
            }
            Step::Discord => {
                self.answers.discord = self.cursor == 0;
                self.go(if self.answers.discord {
                    Step::DiscordId
                } else {
                    Step::Review
                });
            }
            Step::DiscordId => {
                let text = self.input.value().trim().to_string();
                if text.len() >= 10 && text.chars().all(|c| c.is_ascii_digit()) {
                    self.answers.client_id = text;
                    self.go(Step::Review);
                } else {
                    self.error = Some("The Application ID is a long number, digits only.".into());
                }
            }
            Step::Review => match save(&self.answers) {
                Ok(_) => return Some(Outcome::Done),
                Err(e) => self.error = Some(format!("Couldn't save: {e:#}")),
            },
        }
        None
    }
}
