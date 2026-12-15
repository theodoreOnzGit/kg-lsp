// Minimal JS glue for Tauri WebView (falls back cleanly in plain browser preview).
const invoke = window.__TAURI__?.core?.invoke;

const postTextEl = document.getElementById('post-text');
const linkSearchEl = document.getElementById('link-search');
const suggestionsEl = document.getElementById('suggestions');
const attachedEl = document.getElementById('attached-links');
const mediaInputEl = document.getElementById('media-input');
const mediaCountEl = document.getElementById('media-count');
const visibilityEl = document.getElementById('visibility-public');
const visibilityLabelEl = document.getElementById('visibility-label');
const postBtnEl = document.getElementById('post-btn');
const feedEl = document.getElementById('feed');

let attachedNodes = [];
let localPosts = [];

visibilityEl.addEventListener('change', () => {
  visibilityLabelEl.textContent = visibilityEl.checked
    ? 'Public (Wedding Site)'
    : 'Private (Encrypted)';
});

mediaInputEl.addEventListener('change', () => {
  const count = mediaInputEl.files?.length || 0;
  mediaCountEl.textContent = count === 0 ? 'No photos selected' : `${count} photo(s) selected`;
});

const DEMO_NODES = [
  { node_id: 'love:kovan', title: 'Kovan', summary: 'First dinner spot', reason: 'Demo match' },
  { node_id: 'love:touch', title: 'TOUCH Marriage Prep', summary: 'Marriage preparation course', reason: 'Demo match' },
  { node_id: 'love:nov2024', title: 'Nov 2024', summary: 'When we first met', reason: 'Demo match' },
];

async function refreshSuggestions() {
  const postText = postTextEl.value;
  const query = linkSearchEl.value.trim().toLowerCase();
  const hits = invoke
    ? await invoke('suggest_links', { postText, query })
    : DEMO_NODES.filter((n) =>
        !query
          ? postText.toLowerCase().includes(n.title.toLowerCase()) || postText.trim() === ''
          : n.title.toLowerCase().includes(query) || n.summary.toLowerCase().includes(query)
      );

  suggestionsEl.innerHTML = '';
  for (const hit of hits.slice(0, 3)) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'suggestion-btn';
    btn.textContent = `+ ${hit.title} (${hit.reason})`;
    btn.addEventListener('click', () => {
      if (!attachedNodes.includes(hit.node_id)) {
        attachedNodes.push(hit.node_id);
        renderAttached();
      }
    });
    suggestionsEl.appendChild(btn);
  }
}

function renderAttached() {
  attachedEl.innerHTML = '';
  for (const id of attachedNodes) {
    const span = document.createElement('span');
    span.className = 'pill';
    span.textContent = id;
    attachedEl.appendChild(span);
  }
}

function renderFeed(posts) {
  feedEl.innerHTML = '';
  for (const post of posts) {
    const card = document.createElement('article');
    card.className = 'card';
    const vis = post.visibility === 'public' ? 'Public' : 'Private';
    const links = (post.linked_nodes || []).map((id) => `<span class="pill">${id}</span>`).join(' ');
    card.innerHTML = `
      <div class="muted">${vis}</div>
      <p>${post.text}</p>
      <div class="attached-links">${links}</div>
    `;
    feedEl.appendChild(card);
  }
}

postTextEl.addEventListener('input', refreshSuggestions);
linkSearchEl.addEventListener('input', refreshSuggestions);

postBtnEl.addEventListener('click', async () => {
  const text = postTextEl.value.trim();
  if (!text) return;

  const post = {
    id: `post-${Date.now()}`,
    text,
    media: Array.from(mediaInputEl.files || []).map((f) => f.name),
    date_label: null,
    place_label: null,
    visibility: visibilityEl.checked ? 'public' : 'private',
    linked_nodes: [...attachedNodes],
  };

  if (invoke) {
    await invoke('create_post', { post });
    const posts = await invoke('list_posts');
    renderFeed(posts);
  } else {
    localPosts.unshift(post);
    renderFeed(localPosts);
  }

  postTextEl.value = '';
  linkSearchEl.value = '';
  attachedNodes = [];
  renderAttached();
  refreshSuggestions();
});
