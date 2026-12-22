# External sources and management plugins

Design idea recorded December 21, 2026. Revisit after the terminal HUD work.

Organizations should be able to manage work in the tool they choose and use Provost for execution. That tool could be Jira, a homegrown system or anything else. We plan to build Forum later as one option. Organizations can use Provost independently of Forum.

A plugin should let the two sides communicate in both directions.

| Direction | Example |
| --- | --- |
| Management → Provost | A team changes a requirement, answers a question or authorizes work. Provost receives the change with a link to its source. |
| Provost → Management | Provost sends progress, questions, results and supporting evidence back to the place where the team manages the work. |

For example, a team could describe an outcome in Jira. When Provost needs clarification, the question appears on the issue. The team answers there. Provost carries the answer into execution and sends back the verification result.

## Questions for the design

- How does an external source relate to existing Sources, the Contract and individual records?
- Which side can change each fact or authorize action? What happens when both sides edit it?
- How can a plugin preserve identity and history, recover from missed updates and avoid sending a change back in a loop?
- What common interface would let someone build a plugin for their own tool without changing Provost?

The examples illustrate the idea. The plugin interface, permissions and synchronization rules remain open.
