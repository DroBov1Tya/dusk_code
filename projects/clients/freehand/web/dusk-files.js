// Operations that produce browser downloads or consume embedded FreeHand resources.
(() => {
  let catalog;
  async function modelIcons(names) {
    catalog ||= fetch("/model-icons.json").then(response => {
      if (!response.ok) throw new Error("Cannot load model icons.");
      return response.json();
    }).catch(error => { catalog = null; throw error; });
    const data = await catalog;
    function brand(name) {
      const family = String(name || "").toLowerCase().replace(/[^a-z0-9-]/g, "").replace(/\d+$/, "");
      for (const key of [family, family.split("-")[0], family.replace(/-/g,""), family.replace(/ai$/, "")]) {
        for (const slug of [key + "-color", key]) if (Object.hasOwn(data.svg, slug)) return slug;
      }
      return "";
    }
    const icons = {};
    for (const full of names) {
      const parts = full.toLowerCase().split("/");
      const name = parts.pop().split(":")[0].replace(/[^a-z0-9]+/g, "-").replace(/-(?:\d{8}|latest|preview)$/, "");
      const slug = brand(data.family_of[name]) || brand(name) || brand(data.models[name]) || brand(parts.pop());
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
