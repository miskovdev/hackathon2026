// Curated study kit for the demo. Static data keyed to skill ids from skills.json,
// so the UI never invents an endpoint (rule 5 in AGENTS.md): the backend stays the
// source of truth for the path, this file only decorates it.
//
// Movie and video links are YouTube searches: always resolvable, no broken ids.
// Article links go to official docs. Playlist ids are verified public Spotify playlists
// (embeds at https://open.spotify.com/embed/playlist/{id}).
const CONTENT = (function () {
  const yt = (q) =>
    "https://www.youtube.com/results?search_query=" + encodeURIComponent(q);

  const PLAYLISTS = {
    deepFocus: {
      id: "37i9dQZF1DWZeKCadgRdKQ",
      title: "Deep Focus",
      note: "Spotify editorial. Ambient, no vocals — long reading and problem-solving sessions.",
    },
    lofiCoding: {
      id: "37i9dQZF1DZ06evO4pXYMW",
      title: "This Is Lofi for Coding",
      note: "Instrumental lo-fi beats for long coding sprints.",
    },
  };

  // skill id -> theme, for the skills the seed uses. A skill with no theme falls
  // back to its parent's theme, so a path of SQL pulls the backend kit.
  const SKILL_THEME = {
    // backend
    221: "backend", 377: "backend", 92: "backend", 14: "backend", 19: "backend",
    71: "backend", 233: "backend", 204: "backend", 33: "backend",
    // frontend
    7: "frontend", 26: "frontend", 10: "frontend", 22: "frontend", 21: "frontend",
    1159: "frontend",
    // data
    179: "data", 75: "data", 173: "data", 167: "data",
    // ai
    1336: "ai", 1574: "ai", 1319: "ai", 558: "ai", 559: "ai", 612: "ai",
    // devops
    177: "devops", 13: "devops", 88: "devops", 152: "devops", 1183: "devops", 17: "devops",
  };

  const ROLE_THEME = {
    "Senior Backend Engineer": "backend",
    "Frontend Engineer": "frontend",
    "Data Engineer": "data",
    "AI Engineer": "ai",
    "DevOps Engineer": "devops",
  };

  const THEMES = {
    backend: {
      label: "Backend",
      playlists: [PLAYLISTS.lofiCoding, PLAYLISTS.deepFocus],
      movies: [
        { title: "The Social Network (2010)", why: "the cost of shipping fast, and what a real product team looks like.", q: "The Social Network 2010 trailer" },
        { title: "Pirates of Silicon Valley (1999)", why: "the origin story of the platforms you build on.", q: "Pirates of Silicon Valley 1999" },
        { title: "The Imitation Game (2014)", why: "Turing's machine — where computing, and data modelling, begin.", q: "The Imitation Game trailer" },
        { title: "Nerd 2: The Computer Wars (2015)", why: "documentary; the business behind the stacks you pick.", q: "Nerd 2 The Computer Wars documentary" },
      ],
      videos: [
        { title: "SQL explained fast", q: "SQL in 100 seconds fireship" },
        { title: "REST API design, concretely", q: "REST API design explained" },
        { title: "Redis for application data", q: "Redis tutorial for beginners" },
        { title: "Microservices vs monolith, one decision", q: "microservices vs monolith" },
        { title: "PostgreSQL performance basics", q: "PostgreSQL indexing explained" },
      ],
      articles: [
        { title: "SQLBolt — interactive SQL lessons", url: "https://sqlbolt.com/" },
        { title: "PostgreSQL official tutorial", url: "https://www.postgresql.org/docs/current/tutorial.html" },
        { title: "REST API tutorial (restfulapi.net)", url: "https://restfulapi.net/" },
        { title: "Redis documentation", url: "https://redis.io/docs/latest/" },
        { title: "Pro Git, the whole book free", url: "https://git-scm.com/book/en/v2" },
        { title: "microservices.io patterns", url: "https://microservices.io/patterns/" },
      ],
    },
    frontend: {
      label: "Frontend",
      playlists: [PLAYLISTS.lofiCoding, PLAYLISTS.deepFocus],
      movies: [
        { title: "The Social Network (2010)", why: "interfaces, teams, and the trade-off of shipping.", q: "The Social Network 2010 trailer" },
        { title: "Startup.com (2001)", why: "documentary; what building a product costs the people building it.", q: "Startup.com 2001 documentary" },
        { title: "Pirates of Silicon Valley (1999)", why: "the browser wars start here.", q: "Pirates of Silicon Valley 1999" },
      ],
      videos: [
        { title: "TypeScript in a real project", q: "TypeScript for beginners full course" },
        { title: "Vue 3, the modern way", q: "Vue 3 tutorial for beginners" },
        { title: "Modern CSS layout, no tricks", q: "modern CSS layout flexbox grid" },
        { title: "Vite in 5 minutes", q: "Vite 5 minutes" },
        { title: "Accessibility for web UIs", q: "web accessibility for developers" },
      ],
      articles: [
        { title: "MDN JavaScript guide", url: "https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide" },
        { title: "TypeScript Handbook", url: "https://www.typescriptlang.org/docs/handbook/intro.html" },
        { title: "Vue.js official guide", url: "https://vuejs.org/guide/introduction.html" },
        { title: "Learn CSS (web.dev)", url: "https://web.dev/learn/css" },
        { title: "Vite getting started", url: "https://vite.dev/guide/" },
      ],
    },
    data: {
      label: "Data",
      playlists: [PLAYLISTS.deepFocus, PLAYLISTS.lofiCoding],
      movies: [
        { title: "Moneyball (2011)", why: "data beats intuition — the pitch you will make for data roles.", q: "Moneyball 2011 trailer" },
        { title: "The Big Short (2015)", why: "what models miss when nobody checks the data.", q: "The Big Short trailer" },
        { title: "Pixel (2023)", why: "documentary on data visualisation and the people who make it.", q: "Pixel documentary 2023 data visualization" },
        { title: "AlphaGo (2016)", why: "documentary; systems learning from data at the frontier.", q: "AlphaGo documentary trailer" },
      ],
      videos: [
        { title: "Data engineering, end to end", q: "data engineering explained" },
        { title: "pandas, hands-on", q: "pandas tutorial for beginners" },
        { title: "SQL window functions, the big one", q: "SQL window functions explained" },
        { title: "ETL pipelines that don't rot", q: "ETL pipeline design" },
        { title: "NumPy for the first project", q: "NumPy for beginners" },
      ],
      articles: [
        { title: "pandas — getting started", url: "https://pandas.pydata.org/docs/getting_started/index.html" },
        { title: "NumPy for absolute beginners", url: "https://numpy.org/doc/stable/user/absolute_beginners.html" },
        { title: "Python official tutorial", url: "https://docs.python.org/3/tutorial/" },
        { title: "Mode's free SQL analysis tutorials", url: "https://mode.com/sql-tutorial/" },
        { title: "DataTalks.Club — the data engineering community", url: "https://www.datatalks.club/" },
      ],
    },
    ai: {
      label: "AI",
      playlists: [PLAYLISTS.deepFocus, PLAYLISTS.lofiCoding],
      movies: [
        { title: "AlphaGo (2016)", why: "documentary; reinforcement learning you can watch happen.", q: "AlphaGo documentary trailer" },
        { title: "Lo and Behold: Reveries of the Connected World (2015)", why: "Herzog on what networked intelligence does to people.", q: "Lo and Behold Herzog documentary" },
        { title: "Ex Machina (2014)", why: "the evaluation problem: how you test what a model can do.", q: "Ex Machina trailer" },
        { title: "The Imitation Game (2014)", why: "the original machine-learning story.", q: "The Imitation Game trailer" },
      ],
      videos: [
        { title: "RAG, in one pass", q: "RAG retrieval augmented generation explained" },
        { title: "Prompt engineering, full course", q: "prompt engineering full course" },
        { title: "LangChain in a real app", q: "LangChain tutorial project" },
        { title: "OpenAI API in 10 minutes", q: "OpenAI API tutorial" },
        { title: "Evaluating LLM output", q: "LLM evaluation techniques" },
      ],
      articles: [
        { title: "The Prompt Engineering Guide", url: "https://www.promptingguide.ai/" },
        { title: "Pinecone's RAG series", url: "https://www.pinecone.io/learn/series/rag/" },
        { title: "OpenAI Cookbook", url: "https://cookbook.openai.com/" },
        { title: "LangChain docs", url: "https://python.langchain.com/docs/quickstart/" },
        { title: "deeplearning.ai short courses (free)", url: "https://www.deeplearning.ai/short-courses/" },
      ],
    },
    devops: {
      label: "DevOps",
      playlists: [PLAYLISTS.deepFocus, PLAYLISTS.lofiCoding],
      movies: [
        { title: "Revolution OS (2001)", why: "documentary; Linux and the free-software fight your toolchain came from.", q: "Revolution OS documentary" },
        { title: "The Death of \"Superman: The Movie\" (2006)", why: "documentary; a production pipeline that failed — pure ops story.", q: "The Death of Superman movie documentary" },
        { title: "Startup.com (2001)", why: "systems and people under launch pressure.", q: "Startup.com 2001 documentary" },
      ],
      videos: [
        { title: "Docker in 100 seconds", q: "Docker in 100 seconds fireship" },
        { title: "Kubernetes, the honest 10 minutes", q: "Kubernetes in 10 minutes" },
        { title: "Terraform from zero", q: "Terraform tutorial for beginners" },
        { title: "GitHub Actions in practice", q: "GitHub Actions CI CD tutorial" },
        { title: "Linux for developers", q: "Linux for developers command line" },
      ],
      articles: [
        { title: "Docker get started", url: "https://docs.docker.com/get-started/" },
        { title: "Kubernetes tutorials", url: "https://kubernetes.io/docs/tutorials/" },
        { title: "Terraform tutorials (HashiCorp)", url: "https://developer.hashicorp.com/terraform/tutorials" },
        { title: "GitHub Actions docs", url: "https://docs.github.com/en/actions" },
        { title: "AWS getting started", url: "https://docs.aws.amazon.com/" },
        { title: "Microsoft's DevOps overview", url: "https://azure.microsoft.com/en-us/devops/" },
      ],
    },
  };

  function themeForSkill(id, graph) {
    let cur = id;
    for (let i = 0; i < 6 && cur != null; i++) {
      if (SKILL_THEME[cur]) return SKILL_THEME[cur];
      const s = graph.find((x) => x.id === cur);
      cur = s ? s.parent_id : null;
    }
    return null;
  }

  // Themes for the current goal + path, goal first.
  function themesFor(goalLabel, steps, graph) {
    const out = [];
    const push = (t) => {
      if (t && THEMES[t] && !out.includes(t)) out.push(t);
    };
    push(ROLE_THEME[goalLabel]);
    if (!out.length) {
      // Free-text goal: guess from words.
      const l = (goalLabel || "").toLowerCase();
      if (l.includes("ai") || l.includes("machine") || l.includes("llm")) push("ai");
      if (l.includes("front") || l.includes("ui") || l.includes("web")) push("frontend");
      if (l.includes("data")) push("data");
      if (l.includes("devops") || l.includes("infra") || l.includes("cloud")) push("devops");
      if (l.includes("backend") || l.includes("back end")) push("backend");
    }
    for (const s of steps) push(themeForSkill(s.skill_id, graph));
    return out;
  }

  return {
    themesFor,
    THEMES,
    themeLabel: (t) => THEMES[t].label,
    roleTheme: (name) => ROLE_THEME[name] || null,
    yt,
  };
})();
