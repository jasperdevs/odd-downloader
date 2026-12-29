use odd_queue::WindowLine;
use odd_settings::{TerminalCommand, terminal_command};
use odd_tools::{HttpWeb, ProgramRunner, Runner, Tool, ToolSources, ToolStore, Web, app_folders};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Everything outside of this program. Tests have one of their own. Nothing of it is asked for before it is needed.
#[derive(Default)]
pub struct World {
    data: OnceLock<PathBuf>,
    web: Option<Arc<dyn Web>>,
    runner: Option<Arc<dyn Runner>>,
    terminal: OnceLock<Box<dyn TerminalCommand>>,
}

impl World {
    pub fn real() -> Arc<Self> {
        Arc::default()
    }

    /// For tests: a folder, a web, programs, and a PATH that are played.
    pub fn made(
        data: impl Into<PathBuf>,
        web: Arc<dyn Web>,
        runner: Arc<dyn Runner>,
        terminal: Box<dyn TerminalCommand>,
    ) -> Arc<Self> {
        Arc::new(Self {
            data: OnceLock::from(data.into()),
            web: Some(web),
            runner: Some(runner),
            terminal: OnceLock::from(terminal),
        })
    }

    pub(crate) fn data(&self) -> &Path {
        self.data.get_or_init(|| app_folders::data().to_owned())
    }

    pub(crate) fn web(&self) -> Arc<dyn Web> {
        self.web.clone().unwrap_or_else(|| Arc::new(HttpWeb::new()))
    }

    pub(crate) fn programs(&self) -> Programs {
        match &self.runner {
            Some(runner) => Programs { runner: runner.clone(), own: None },
            None => {
                let own = Arc::new(ProgramRunner::new());
                Programs { runner: own.clone(), own: Some(own) }
            }
        }
    }

    pub(crate) fn tools(&self, programs: &Programs) -> ToolStore {
        let web = self.web();
        ToolStore::new(self.data().join("tools"), ToolSources::new(web.clone()), web, programs.runner.clone())
    }

    pub(crate) fn terminal(&self) -> &dyn TerminalCommand {
        &**self.terminal.get_or_init(terminal_command::here)
    }

    pub(crate) fn window(&self) -> WindowLine {
        WindowLine::new(self.data())
    }
}

/// Starts programs. When it is dropped, the yt-dlp that waits for the next link is ended.
pub(crate) struct Programs {
    pub runner: Arc<dyn Runner>,
    own: Option<Arc<ProgramRunner>>,
}

impl Drop for Programs {
    fn drop(&mut self) {
        if let Some(own) = &self.own {
            own.close();
        }
    }
}

/// The helper that somebody means.
pub(crate) fn tool_named(name: &str) -> Option<Tool> {
    Tool::ALL.into_iter().find(|tool| odd_base::text::same(tool.name(), name))
}
