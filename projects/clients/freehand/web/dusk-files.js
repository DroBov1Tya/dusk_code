// Operations that produce browser downloads or consume embedded FreeHand resources.
(() => {
  let catalog;
  async function modelIcons(names) {
    catalog ||= fetch("/model-icons.json").then(response => {
      if (!response.ok) throw new Error("Cannot load model icons.");
      return response.json();
    }).catch(error => { catalog = null; throw error; });
    const data = await catalog;
    const normalize = value => value.toLowerCase().match(/[a-z0-9]+/g)?.join("-") || "";
    function brand(value) {
      if (!value) return "";
      const word = normalize(value);
      const keys = [word, word.replace(/\d+$/, ""), word.replace(/-/g, ""), word.split("-")[0], word.replace(/ai$/, "")];
      for (const key of keys) {
        for (const slug of [key + "-color", key]) if (Object.hasOwn(data.svg, slug)) return slug;
      }
      return "";
    }
    const icons = {};
    const heads = new Set(data.heads);
    for (const full of names) {
      const path = full.split("/");
      const name = normalize(path.pop().split(":")[0])
        .replace(/(?:-(?:\d{8}|\d{4}-\d{2}-\d{2}|latest|preview|free|thinking|exp))+$/, "");
      const words = name.split("-");
      // A gateway or fine-tune can prefix a catalog ID and append a size or variant.
      const named = words.map(word => word.replace(/\d+$/, "")).filter(word => heads.has(word));
      let slug = "";
      for (let i = 0; i < words.length && !slug; i++) {
        const suffix = words.slice(i).join("-");
        if (Object.hasOwn(data.models, suffix) || Object.hasOwn(data.family_of, suffix)) {
          const family = data.family_of[suffix];
          slug = brand(family) || brand(words[i]) || brand(data.families[family]) || brand(data.models[suffix]);
        }
      }
      for (const head of named) slug ||= brand(head) || brand(data.families[head]);
      for (const word of words) slug ||= brand(word);
      for (const maker of path.reverse()) slug ||= brand(maker);
      if (slug) icons[full] = slug;
    }
    return {icons};
  }
  const iconURLs = new Map();
  async function iconURL(slug) {
    if (!iconURLs.has(slug)) {
      const {svg} = await catalog;
      if (Object.hasOwn(svg, slug)) {
        iconURLs.set(slug, URL.createObjectURL(new Blob([svg[slug]], {type:"image/svg+xml"})));
      }
    }
    return iconURLs.get(slug);
  }

  function download(url, name) {
    const a = document.createElement("a");
    a.href = url; a.download = name;
    document.body.append(a); a.click(); a.remove();
    if (url.startsWith("blob:")) setTimeout(() => URL.revokeObjectURL(url), 60000);
  }
  window.duskFiles = {modelIcons, iconURL, download};
})();
