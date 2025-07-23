const form = document.getElementById("query-form");
const input = document.getElementById("query-input");
const results = document.getElementById("results");

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  const query = input.value.trim();
  if (!query) return;

  const res = await fetch("/query", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ query }),
  });

  const data = await res.json(); // [{ id, content, tags }]
  renderResults(data);
  input.value = "";
});

function renderResults(objects) {
  results.innerHTML = "";
  if (objects.length === 0) {
    results.innerHTML = '<div class="object">No results.</div>';
    return;
  }

  for (const obj of objects) {
    const div = document.createElement("div");
    div.className = "object";
    div.innerHTML = `
          <div>${escapeHTML(obj.content)}</div>
          <div class="tags">Tags: ${obj.tags
            .map((t) => `<code>${t}</code>`)
            .join(", ")}</div>
        `;
    results.appendChild(div);
  }
}

function escapeHTML(str) {
  return str.replace(
    /[&<>'"]/g,
    (c) =>
      ({
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        "'": "&#39;",
        '"': "&quot;",
      }[c])
  );
}
