//! A copy of an item's file for another program, by how far it is. No system is asked: what one says is made up.

use crate::client::Client;
use crate::item::Held;
use crate::paper::Paper;
use mikoshi_domain::content::copy::{Answer, Handed, Step};
use mikoshi_state::command::Command as Asked;
use mikoshi_state::request::{Heard, Listen, Source};

/// How it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Copied {
    /// It is fetched.
    Coming,
    /// The system has it, and hasn't answered.
    Asked,
    /// The system took it.
    Taken,
    /// The same, where another copy was changed before.
    Changed,
    /// The person chose no program.
    Dismissed,
    /// The system has no program for it.
    Nothing,
    /// It holds something else than its name says.
    Refused,
    /// It holds a macro.
    Macro,
    /// The system failed.
    Failed,
}

/// What it is a copy of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Of {
    /// A Word document, for which a card stands.
    Word,
    Picture,
    Pdf,
}

/// One that a person asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Copy {
    pub of: Of,
    pub stands: Copied,
}

impl Copy {
    /// By its name in `LOOK_SCREEN`: `copy-` and how it stands, after `picture-` or `pdf-` where it is of one.
    pub fn of(name: &str) -> Option<Self> {
        let (of, stands) = match name.split_once("copy-")? {
            ("", stands) => (Of::Word, stands),
            ("picture-", stands) => (Of::Picture, stands),
            ("pdf-", stands) => (Of::Pdf, stands),
            _ => return None,
        };
        let stands = match stands {
            "coming" => Copied::Coming,
            "asked" => Copied::Asked,
            "taken" => Copied::Taken,
            "changed" => Copied::Changed,
            "dismissed" => Copied::Dismissed,
            "nothing" => Copied::Nothing,
            "refused" => Copied::Refused,
            "macro" => Copied::Macro,
            "failed" => Copied::Failed,
            _ => return None,
        };
        Some(Self { of, stands })
    }

    /// The item that it is of.
    pub fn held(self) -> Held {
        match self.of {
            Of::Word => Held::Word(None),
            Of::Picture => Held::Picture,
            Of::Pdf => Held::Pdf(Paper::Drawn),
        }
    }

    /// Asks for it, and says what the system would.
    pub fn open(self, client: &mut Client) {
        let Some(item) = self.held().detail().map(|it| it.item) else {
            return;
        };
        client.ask(Asked::OpenCopy(item.id));
        let answer = |answer| {
            Heard::Handed(Handed {
                answer,
                changed: Vec::new(),
            })
        };
        let heard = match self.stands {
            Copied::Coming => Heard::Copy(Step::Fetched(item.size * 3 / 8)),
            Copied::Asked => Heard::Copy(Step::Handed),
            Copied::Taken => answer(Answer::Opened),
            Copied::Changed => Heard::Handed(Handed {
                answer: Answer::Opened,
                changed: vec!["/home/ada/.cache/mikoshi/copies/5f0c2a91/harbor-plan.docx".into()],
            }),
            Copied::Dismissed => answer(Answer::Dismissed),
            Copied::Nothing => answer(Answer::NoProgram),
            Copied::Refused => answer(Answer::Refused),
            Copied::Macro => answer(Answer::Macro),
            Copied::Failed => answer(Answer::Unable(
                "The system's file portal is not here.".to_owned(),
            )),
        };
        let is_copy = |it: &Listen| matches!(it.source, Source::Copy(_));
        if let Some(listen) = client.state().listens().into_iter().find(is_copy) {
            client.hear(&listen, heard);
        }
    }
}
