const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const catalog = require("../web/model-icons.json");

test("resolves the model family inside gateway and fine-tune names", async () => {
  const window = {};
  const fetch = async () => ({ ok: true, json: async () => catalog });
  vm.runInNewContext(fs.readFileSync(require.resolve("../web/dusk-files.js"), "utf8"), { window, fetch });
  const expected = {
    "SMK/qwen4-uncensored": "qwen-color",
    "nanogpt/EVA-Qwen2.5-32B-v0.2": "qwen-color",
    "nanogpt/EVA-LLaMA-3.33-70B-V0.0": "meta-color",
    "nanogpt/glm-4.6-derestricted-v5": "zai",
  };
  const { icons } = await window.duskFiles.modelIcons([...Object.keys(expected), "local/custom-model"]);
  assert.deepEqual({ ...icons }, expected);
});
