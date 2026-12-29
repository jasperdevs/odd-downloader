use odd_commands::Run;
use std::sync::mpsc::{Sender, channel};

type Say = Box<dyn FnOnce(&Run) + Send>;

enum Word {
    Say(Say, Sender<()>),
    Over,
}

/// Lets the engine say something in the terminal, from any of its threads. What listens to the engine may outlive a
/// [`Run`] and so can't have it. This one can be kept: once the command is over, it says nothing any more.
#[derive(Clone)]
pub(crate) struct Teller(Sender<Word>);

impl Teller {
    /// Has it said when this returns, so that all lines stay in their order.
    pub fn say(&self, say: impl FnOnce(&Run) + Send + 'static) {
        let (done, is_done) = channel();
        if self.0.send(Word::Say(Box::new(say), done)).is_ok() {
            // An error means that the command is over.
            _ = is_done.recv();
        }
    }
}

/// Does this work with somebody who says what the engine tells.
pub(crate) fn with_teller<T>(run: &Run, work: impl FnOnce(&Teller) -> T) -> T {
    struct Over(Sender<Word>);
    impl Drop for Over {
        fn drop(&mut self) {
            _ = self.0.send(Word::Over);
        }
    }
    let (tell, told) = channel();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            while let Ok(Word::Say(say, done)) = told.recv() {
                say(run);
                _ = done.send(());
            }
        });
        // Also after a panic. Otherwise the thread would wait for ever.
        let _over = Over(tell.clone());
        work(&Teller(tell))
    })
}
