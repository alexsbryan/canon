# contrib

Programs canon calls but does not ship inside its binary.

## Set up a machine once

canon checks each new rule against what it already says (`add`, `amend`, `conflicts`). Three steps a machine:

1. **Serve the models.** Download a decision model (Clef-Flash, `ggml-org/Clef-Flash-GGUF`, 6.7 GB) and an
   embedding model (Qwen3-Embedding-0.6B, 0.6 GB). Copy `models.ini` to `~/.config/canon-models/models.ini`
   and set the two paths. Keep this running, however you keep services (launchd, systemd --user, a tmux pane):

   ```sh
   llama-server --models-preset ~/.config/canon-models/models.ini --port 9742 --sleep-idle-seconds 1800
   ```

   One server and one port, for both. A model loads on its first ask (about 12 s for Clef) and is freed after
   half an hour idle.
2. **Put the adapters on PATH:**
   `ln -s "$PWD/contrib/judge-decision" ~/.local/bin/canon-judge && ln -s "$PWD/contrib/embed-openai" ~/.local/bin/canon-embed`
3. **Turn them on for every repository and session:** set `CANON_JUDGE=canon-judge` and `CANON_EMBED=canon-embed`
   in your shell profile, and in `~/.claude/settings.json` under `env` for agent sessions.

A machine with no model server of its own sets `CANON_MODELS=http://<host>:9742` to use another's. With the server
down, canon says "could not judge" and still writes the rule.

**`judge-decision`** answers canon's judge (Python 3, stdlib only). At `add`,
`amend` and `conflicts`, canon asks it how a rule relates to the rules near it.
It works with any decision model served by llama.cpp's `/v1/systemone`.

`CANON_MODELS` names the server, default `http://127.0.0.1:9742`; `JUDGE_MODEL` the model, default `judge`.
`JUDGE_PARALLEL` sets how many pairs are asked at once. The default is 8; match
it to the server's `--parallel` slots. canon runs the judge once per check,
with every pair in it. The adapter prints each answer as it arrives and sets no
timeout of its own; canon stops a judge only after 10 minutes with no answer.

Any program can be a judge. It reads `{"pairs": [{"new_id", "new", "old_id",
"old", "area"}]}` on stdin and prints one `{"new_id", "old_id", "relation", "p"}`
line per pair. The file header gives the wire.

**`embed-openai`** turns rules into vectors through any OpenAI-compatible
`/v1/embeddings` server (Python 3, stdlib only), so canon finds the rules near
a new one by meaning as well as by shared words. It asks `CANON_MODELS` for the model `EMBED_MODEL`,
default `embed`.

Any program can embed. It reads `{"texts": [{"id", "text"}]}` on stdin and
prints one `{"id", "vector"}` line per text.
