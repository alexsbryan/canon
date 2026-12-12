# contrib

Programs canon calls but does not ship inside its binary.

**`judge-decision`** answers canon's judge (Python 3, stdlib only). At `add`,
`amend` and `conflicts`, canon asks it how a rule relates to the rules near it.
It works with any decision model served by llama.cpp's `/v1/systemone`.

```sh
llama-server -m <decision model gguf> --port 9742 -b 4096 -ub 4096
canon config set judge "python3 /path/to/contrib/judge-decision"
```

`JUDGE_ENDPOINT` names another server. The default is `http://127.0.0.1:9742`.
`JUDGE_PARALLEL` sets how many pairs are asked at once. The default is 8; match
it to the server's `--parallel` slots. canon runs the judge once per check,
with every pair in it. The adapter prints each answer as it arrives and sets no
timeout of its own; canon stops a judge only after 10 minutes with no answer.

Any program can be a judge. It reads `{"pairs": [{"new_id", "new", "old_id",
"old", "area"}]}` on stdin and prints one `{"new_id", "old_id", "relation", "p"}`
line per pair. The file header gives the wire.

**`embed-openai`** turns rules into vectors through any OpenAI-compatible
`/v1/embeddings` server (Python 3, stdlib only), so canon finds the rules near
a new one by meaning as well as by shared words. `EMBED_ENDPOINT` names the
server; the default is `http://127.0.0.1:9743`.

```sh
llama-server -m <embedding model gguf> --port 9743 --embedding --pooling last
canon config set embed "python3 /path/to/contrib/embed-openai"
```

Any program can embed. It reads `{"texts": [{"id", "text"}]}` on stdin and
prints one `{"id", "vector"}` line per text.
