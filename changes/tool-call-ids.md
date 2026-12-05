Fixed
A turn on a local model server (llama.cpp, LM Studio, Ollama, vLLM and others) no longer fails with "cannot store the tool calls: UNIQUE constraint failed" when the server gives tool calls an empty ID or reuses one, such as `call_0` at every step: such a call gets a fresh ID, used for its result, its record and what the clients show.
