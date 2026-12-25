use crate::engine::reducer::actor_commands::{ActorCommandContext, handle_actor_command_used};
use crate::engine::reducer::context::ReduceCtx;

pub(crate) fn handle_actor_command_used_event(
    ctx: &mut ReduceCtx<'_>,
    command_id: &str,
    command_context: &ActorCommandContext<'_>,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let outbox = &mut *ctx.outbox;
    if let Some(new_lines) =
        handle_actor_command_used(state, content, command_id, command_context, outbox)
    {
        lines.extend(new_lines.0);
    }
}
