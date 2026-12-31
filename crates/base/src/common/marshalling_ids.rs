// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/marshallingIds.ts.
//!
//! Numeric identifiers used to mark objects during marshalling. The ids are part of the wire
//! format, so the discriminant of each variant matches the TypeScript enum.

/// Identifier for a marshalled object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum MarshalledId {
    Uri = 1,
    Regexp,
    ScmResource,
    ScmResourceGroup,
    ScmProvider,
    CommentController,
    CommentThread,
    CommentThreadInstance,
    CommentThreadReply,
    CommentNode,
    CommentThreadNode,
    TimelineActionContext,
    NotebookCellActionContext,
    NotebookActionContext,
    TerminalContext,
    TestItemContext,
    Date,
    TestMessageMenuArgs,
    ChatViewContext,
    LanguageModelToolResult,
    LanguageModelTextPart,
    LanguageModelThinkingPart,
    LanguageModelPromptTsxPart,
    LanguageModelDataPart,
    AgentSessionContext,
    ChatResponsePullRequestPart,
}

impl MarshalledId {
    /// Returns the numeric id used in marshalled data.
    pub fn id(self) -> i32 {
        self as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_the_wire_format() {
        assert_eq!(MarshalledId::Uri.id(), 1);
        assert_eq!(MarshalledId::Regexp.id(), 2);
        assert_eq!(MarshalledId::ChatResponsePullRequestPart.id(), 26);
    }
}
