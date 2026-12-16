# AI usage

## Tools used

Claude Code (Anthropic), running several agents in parallel.

## What the AI did

- Read the assignment and turned it into a checklist.
- Wrote the backend, the frontend, the migration, the tests and the documentation.
- Ran the tests and went through the workflow.

## Decisions made by the candidate

- React with Vite, Axum, PostgreSQL in Docker Compose, and Redis with a TTL.
- Keep only what the assignment lists. Extra endpoints, a 2FA attempt limit and three packages were removed for this reason.
- Limit CPU and memory use so that the project runs on a 16 GB laptop.

## What was manually changed

TODO (candidate): list the changes you made by hand, or state that there were none.
