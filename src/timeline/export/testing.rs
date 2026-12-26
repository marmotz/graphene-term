use super::Document;
use crate::timeline::BlockId;
use crate::timeline::testing::Session;

/// The export of every finished block of `session`.
pub fn document(session: &Session) -> Document {
    let ids: Vec<BlockId> = session.timeline.blocks().iter().map(|b| b.id).collect();
    Document::capture(&session.timeline, &ids).expect("nothing to export")
}
