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
Any program can be a judge if it reads canon's JSON on stdin and prints one
`{"id", "relation", "p"}` line per rule. The file header gives the wire.
