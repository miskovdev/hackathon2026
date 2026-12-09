/* Catalog: career goals (roles / stacks / projects) mapped onto skill ids from skills.js,
   plus curated recommendation content. All demo data — swap for a real source later. */
window.WP = window.WP || {};

WP.LEVELS = ['None', 'Aware', 'Beginner', 'Working', 'Advanced', 'Expert'];

WP.TRACKS = {
  backend:  { label: 'Backend',          color: '#4f46e5' },
  frontend: { label: 'Frontend',         color: '#0891b2' },
  ai:       { label: 'AI & ML',          color: '#c026d3' },
  devops:   { label: 'DevOps & Platform', color: '#ea580c' },
  data:     { label: 'Data',             color: '#059669' },
  mobile:   { label: 'Mobile',           color: '#db2777' },
  qa:       { label: 'Quality',          color: '#ca8a04' },
  lead:     { label: 'Leadership',       color: '#475569' }
};

/* kind: role | stack | project.  rank: seniority inside a track (1 junior … 4 principal/lead).
   skills: { skillId: targetLevel (1-5) }.  kw: keywords used by the (simulated) agent. */
WP.GOALS = [
  // ───────── Backend ladder
  { id: 'backend-eng', kind: 'role', title: 'Backend Engineer', track: 'backend', rank: 2,
    blurb: 'Ships reliable APIs and owns a service end to end.',
    skills: { 33: 3, 14: 3, 377: 3, 233: 3, 13: 2, 92: 3 },
    capstone: 'Build and deploy a small REST service with a database and CI.',
    kw: ['backend', 'api', 'server', 'node', 'database'] },
  { id: 'backend-senior', kind: 'role', title: 'Senior Backend Engineer', track: 'backend', rank: 3,
    blurb: 'Designs services, tunes data stores and mentors the team.',
    skills: { 33: 4, 14: 4, 377: 4, 71: 4, 13: 3, 17: 3, 19: 3, 233: 4, 1183: 3, 88: 2, 134: 2 },
    capstone: 'Design, deploy and monitor a two-service system with a written design doc.',
    kw: ['senior backend', 'microservice', 'scal', 'distributed', 'design systems', 'backend'] },
  { id: 'architect', kind: 'role', title: 'Solutions Architect', track: 'backend', rank: 4,
    blurb: 'Shapes system-wide technical direction across teams.',
    skills: { 71: 5, 17: 4, 88: 3, 152: 3, 14: 4, 238: 3, 19: 4, 377: 5, 134: 3, 13: 4 },
    capstone: 'Write an architecture decision record for a multi-team platform and present it.',
    kw: ['architect', 'principal', 'staff', 'system design', 'big picture', 'cloud'] },

  // ───────── Frontend ladder
  { id: 'frontend-eng', kind: 'role', title: 'Frontend Engineer', track: 'frontend', rank: 2,
    blurb: 'Builds accessible, performant interfaces.',
    skills: { 7: 3, 26: 3, 9: 3, 21: 3, 22: 3, 233: 3, 452: 2 },
    capstone: 'Ship a small SPA with tests and a deployed preview.',
    kw: ['frontend', 'ui', 'react', 'web', 'interface'] },
  { id: 'frontend-senior', kind: 'role', title: 'Senior Frontend Engineer', track: 'frontend', rank: 3,
    blurb: 'Owns architecture, quality and performance of a web app.',
    skills: { 7: 4, 26: 4, 9: 4, 113: 3, 452: 3, 521: 3, 22: 4, 1159: 3, 118: 2, 70: 3, 1183: 2 },
    capstone: 'Take one app route from design to production with e2e tests and performance budgets.',
    kw: ['senior frontend', 'next', 'performance', 'design system', 'frontend'] },

  // ───────── AI
  { id: 'ai-eng', kind: 'role', title: 'AI Engineer', track: 'ai', rank: 3,
    blurb: 'Turns LLMs into dependable products: retrieval, agents, evals.',
    skills: { 75: 4, 1574: 4, 612: 3, 1319: 4, 558: 4, 559: 4, 430: 3, 13: 3, 385: 2, 1628: 3, 233: 3, 256: 3 },
    capstone: 'Ship an LLM-powered assistant with retrieval, evals and a graceful fallback when the model fails.',
    kw: ['ai', 'llm', 'gpt', 'agent', 'rag', 'chatbot', 'prompt', 'machine learning', 'generative', 'copilot', 'claude'] },
  { id: 'data-eng', kind: 'role', title: 'Data Engineer', track: 'data', rank: 3,
    blurb: 'Builds the pipelines and warehouses analysts rely on.',
    skills: { 75: 4, 92: 4, 14: 4, 179: 4, 173: 4, 96: 3, 13: 3, 204: 3, 233: 3 },
    capstone: 'Build an ingest → clean → serve pipeline with data-quality checks.',
    kw: ['data', 'pipeline', 'etl', 'warehouse', 'analytics', 'sql', 'pandas'] },

  // ───────── DevOps & Platform
  { id: 'devops-eng', kind: 'role', title: 'DevOps Engineer', track: 'devops', rank: 2,
    blurb: 'Automates delivery and keeps environments reproducible.',
    skills: { 204: 3, 97: 3, 13: 3, 233: 3, 1183: 3, 17: 3, 72: 2, 152: 2 },
    capstone: 'Automate build, test and deploy of a sample service to the cloud.',
    kw: ['devops', 'ci', 'deploy', 'automation', 'pipeline', 'infrastructure'] },
  { id: 'platform-eng', kind: 'role', title: 'Platform / SRE Engineer', track: 'devops', rank: 3,
    blurb: 'Builds the paved road: Kubernetes, IaC and observability.',
    skills: { 88: 4, 152: 4, 17: 4, 13: 4, 204: 4, 134: 3, 1183: 4, 97: 3, 71: 3 },
    capstone: 'Stand up a cluster with IaC, dashboards, alerts and a failure drill.',
    kw: ['sre', 'platform', 'kubernetes', 'reliability', 'production', 'on-call', 'observability', 'uptime'] },

  // ───────── Mobile
  { id: 'mobile-dev', kind: 'role', title: 'Mobile Developer (Flutter)', track: 'mobile', rank: 2,
    blurb: 'Builds cross-platform apps from one Dart codebase.',
    skills: { 186: 3, 42: 3, 139: 3, 377: 3, 233: 3, 110: 2 },
    capstone: 'Publish a working app to a test track with sign-in and offline state.',
    kw: ['mobile', 'app', 'flutter', 'android', 'ios', 'phone'] },

  // ───────── Quality ladder
  { id: 'qa-auto', kind: 'role', title: 'QA Automation Engineer', track: 'qa', rank: 2,
    blurb: 'Automates regression checks and guards releases.',
    skills: { 386: 3, 414: 3, 150: 3, 74: 3, 378: 2, 377: 2, 225: 2, 233: 2, 7: 2 },
    capstone: 'Automate a smoke + regression suite for a sample app.',
    kw: ['qa', 'quality', 'testing', 'test automation'] },
  { id: 'sdet', kind: 'role', title: 'SDET', track: 'qa', rank: 3,
    blurb: 'Engineers test infrastructure like a product.',
    skills: { 414: 4, 521: 4, 7: 4, 26: 3, 452: 3, 377: 4, 1183: 3, 13: 2, 233: 3, 74: 4, 386: 4, 378: 3 },
    capstone: 'Build a CI-integrated Playwright suite with API checks and flaky-test reporting.',
    kw: ['sdet', 'test infrastructure', 'playwright', 'quality engineer', 'automation engineer'] },

  // ───────── Leadership (vertical from any track)
  { id: 'tech-lead', kind: 'role', title: 'Tech Lead', track: 'lead', rank: 4, ladder: 'management',
    blurb: 'Leads delivery for a squad while still hands-on.',
    skills: { 231: 4, 60: 3, 225: 3, 233: 4, 71: 3, 17: 3, 13: 3, 232: 3, 377: 4 },
    capstone: 'Plan and run a two-week delivery cycle for a squad, then write a retro.',
    kw: ['lead', 'tech lead', 'team lead', 'mentor', 'guide a team', 'own delivery'] },
  { id: 'eng-manager', kind: 'role', title: 'Engineering Manager', track: 'lead', rank: 4, ladder: 'management',
    blurb: 'Grows people and teams; owns outcomes, not code.',
    skills: { 60: 4, 231: 5, 232: 4, 225: 4, 233: 3, 17: 2 },
    capstone: 'Run a quarter plan with goals, 1:1s and a hiring scorecard.',
    kw: ['manager', 'people', 'manage', 'hiring', 'management', 'engineering manager'] },

  // ───────── New stacks
  { id: 'stack-go', kind: 'stack', title: 'Go (Golang) backend', track: 'backend',
    blurb: 'Concurrency, small binaries, cloud-native services.',
    skills: { 52: 4, 13: 3, 14: 3, 377: 3, 71: 3, 19: 3, 233: 3, 1183: 2 },
    capstone: 'Port one endpoint of an existing service to Go and benchmark it.',
    kw: ['go', 'golang', 'concurrency', 'goroutine'] },
  { id: 'stack-flutter', kind: 'stack', title: 'Flutter & Dart', track: 'mobile',
    blurb: 'One codebase for iOS, Android and web.',
    skills: { 186: 4, 42: 4, 139: 3, 110: 2, 111: 2, 377: 3 },
    capstone: 'Clone a favourite app screen in Flutter with live data.',
    kw: ['flutter', 'dart', 'cross-platform'] },
  { id: 'stack-nest', kind: 'stack', title: 'TypeScript full-stack (Nest.js)', track: 'backend',
    blurb: 'Typed APIs with Nest.js and a React client.',
    skills: { 26: 4, 163: 4, 14: 3, 13: 3, 9: 3, 377: 4 },
    capstone: 'Ship a typed CRUD app with auth, migrations and e2e tests.',
    kw: ['nest', 'typescript', 'full-stack', 'fullstack'] },
  { id: 'stack-py-data', kind: 'stack', title: 'Python for data work', track: 'data',
    blurb: 'Pandas, NumPy and SQL for analysis and light ML.',
    skills: { 75: 4, 173: 4, 167: 3, 92: 3, 385: 2 },
    capstone: 'Explore a public dataset and publish a short findings notebook.',
    kw: ['python', 'pandas', 'numpy', 'notebook'] },

  // ───────── Projects
  { id: 'proj-rag', kind: 'project', title: 'Ship a RAG support chatbot', track: 'ai',
    blurb: 'Answer customer questions from your own docs, with citations.',
    skills: { 75: 3, 1319: 4, 612: 3, 558: 3, 559: 3, 430: 3, 13: 2, 19: 2 },
    capstone: 'Deploy the chatbot to a staging URL with 20 evaluation questions.',
    kw: ['chatbot', 'rag', 'support bot', 'documents', 'knowledge base'] },
  { id: 'proj-services', kind: 'project', title: 'Split a monolith into services', track: 'backend',
    blurb: 'Carve out a first service safely, with messaging and monitoring.',
    skills: { 71: 4, 13: 3, 88: 3, 238: 3, 1183: 3, 134: 3, 377: 4, 14: 3 },
    capstone: 'Extract one bounded context behind an API with a rollback plan.',
    kw: ['monolith', 'migrate', 'migration', 'microservices'] },
  { id: 'proj-mobile', kind: 'project', title: 'Launch a mobile app v1', track: 'mobile',
    blurb: 'From wireframe to first beta users.',
    skills: { 42: 3, 186: 3, 139: 3, 377: 3, 118: 2, 233: 3 },
    capstone: 'Invite 10 beta testers and fix their top 3 issues.',
    kw: ['launch app', 'mobile app', 'beta'] },
  { id: 'proj-dash', kind: 'project', title: 'Build an analytics dashboard', track: 'data',
    blurb: 'Turn raw data into a dashboard stakeholders open daily.',
    skills: { 92: 3, 173: 3, 315: 3, 130: 3, 75: 3 },
    capstone: 'Publish a dashboard with 5 KPIs and a data-refresh schedule.',
    kw: ['dashboard', 'kpi', 'reporting', 'bi'] }
];

/* ─────────────── Recommendation content ───────────
   tags: track names or 'all'.  skills: skill ids the item helps with.
   Videos/movies link to a search so demo links never go stale. Articles link to real docs. */
WP.MOVIES = [
  { title: 'Ex Machina', year: 2014, kind: 'Film', tags: ['ai'], why: 'A tight thriller about testing an AI system — a gut-level primer on evaluation and alignment.' },
  { title: 'Her', year: 2013, kind: 'Film', tags: ['ai', 'frontend'], why: 'Conversational interfaces done as product design. Watch for what makes the assistant feel trustworthy.' },
  { title: 'AlphaGo', year: 2017, kind: 'Documentary', tags: ['ai'], why: 'How a learning system beat the best human player — and what the researchers got wrong along the way.' },
  { title: 'Coded Bias', year: 2020, kind: 'Documentary', tags: ['ai', 'data'], why: 'Why evals and data provenance matter once your model touches real people.' },
  { title: 'The Imitation Game', year: 2014, kind: 'Film', tags: ['ai', 'data'], why: 'Problem decomposition under pressure — the original “build a machine to beat the machine”.' },
  { title: 'Moneyball', year: 2011, kind: 'Film', tags: ['data', 'lead'], why: 'Data-driven decisions against intuition, and the politics of changing how a team works.' },
  { title: 'Hidden Figures', year: 2016, kind: 'Film', tags: ['data', 'lead'], why: 'Rigorous computation plus the advocacy it takes to get your work trusted.' },
  { title: 'Apollo 13', year: 1995, kind: 'Film', tags: ['devops', 'qa', 'lead'], why: 'Incident response masterclass: constraints, triage, and a team improvising with what is on the table.' },
  { title: 'Chernobyl', year: 2019, kind: 'Series', tags: ['devops', 'qa', 'lead'], why: 'A study in ignoring warning signals. Pairs well with reading about blameless post-mortems.' },
  { title: 'Sully', year: 2016, kind: 'Film', tags: ['qa', 'devops'], why: 'Simulations vs. reality: why the human factor belongs in every test plan.' },
  { title: 'Mr. Robot', year: 2015, kind: 'Series', tags: ['devops', 'backend'], why: 'Linux, networking and a lot of terminal time — surprisingly accurate and very motivating.' },
  { title: 'Silicon Valley', year: 2014, kind: 'Series', tags: ['backend', 'lead', 'all'], why: 'Comedy about architecture choices, scaling pains and founder-vs-engineer tension.' },
  { title: 'Halt and Catch Fire', year: 2014, kind: 'Series', tags: ['backend', 'lead'], why: 'Four seasons of teams building, pivoting and burning out — a lesson in leading builders.' },
  { title: 'The Social Network', year: 2010, kind: 'Film', tags: ['frontend', 'backend'], why: 'What shipping fast looks like — including the trade-offs nobody puts in the demo.' },
  { title: 'Searching', year: 2018, kind: 'Film', tags: ['frontend'], why: 'A thriller told entirely through screens: great for thinking about UI as narrative.' },
  { title: 'BlackBerry', year: 2023, kind: 'Film', tags: ['mobile', 'lead'], why: 'What happens when a platform shifts and a team doesn’t adapt.' },
  { title: 'Steve Jobs', year: 2015, kind: 'Film', tags: ['mobile', 'frontend'], why: 'Product obsession, launch pressure and what “insanely great” costs a team.' },
  { title: 'Whiplash', year: 2014, kind: 'Film', tags: ['all'], why: 'Deliberate practice at its most extreme — a useful warning as well as a motivator.' },
  { title: 'Jiro Dreams of Sushi', year: 2011, kind: 'Documentary', tags: ['all'], why: 'Mastery through repetition: the case for polishing fundamentals.' }
];

WP.VIDEOS = [
  { title: 'Docker in 100 Seconds', channel: 'Fireship', type: 'Quick overview', tags: ['devops', 'backend'], skills: [13] },
  { title: 'Docker Tutorial for Beginners (full course)', channel: 'TechWorld with Nana', type: 'Tutorial', tags: ['devops', 'backend'], skills: [13] },
  { title: 'Kubernetes Tutorial for Beginners (full course)', channel: 'TechWorld with Nana', type: 'Tutorial', tags: ['devops'], skills: [88] },
  { title: 'Terraform Course – Automate your AWS cloud infrastructure', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['devops'], skills: [152, 17] },
  { title: 'Grafana tutorial for beginners', channel: 'Grafana Labs', type: 'Tutorial', tags: ['devops'], skills: [134] },
  { title: 'The Missing Semester of Your CS Education', channel: 'MIT', type: 'Course', tags: ['devops', 'backend'], skills: [204, 97, 233] },
  { title: 'Git and GitHub for Beginners – Crash Course', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['all'], skills: [233] },
  { title: 'Intro to Large Language Models', channel: 'Andrej Karpathy', type: 'Talk', tags: ['ai'], skills: [1574, 558] },
  { title: 'Let’s build GPT: from scratch, in code, spelled out', channel: 'Andrej Karpathy', type: 'Deep dive', tags: ['ai'], skills: [385, 1574] },
  { title: 'But what is a neural network?', channel: '3Blue1Brown', type: 'Explainer', tags: ['ai'], skills: [385] },
  { title: 'What is Retrieval-Augmented Generation (RAG)?', channel: 'IBM Technology', type: 'Quick overview', tags: ['ai'], skills: [1319] },
  { title: 'Prompt Engineering Tutorial', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['ai'], skills: [559, 558] },
  { title: 'Claude Code best practices', channel: 'Anthropic', type: 'Talk', tags: ['ai'], skills: [1628] },
  { title: 'FastAPI Course for Beginners', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['ai', 'backend'], skills: [430, 75] },
  { title: 'Python Pandas Tutorial', channel: 'Corey Schafer', type: 'Tutorial', tags: ['data', 'ai'], skills: [173, 75] },
  { title: 'Data Engineering Course for Beginners', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['data'], skills: [179] },
  { title: 'Learn PostgreSQL Tutorial – Full Course for Beginners', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['backend', 'data'], skills: [14, 92] },
  { title: 'Microservices explained – the What, Why and How?', channel: 'TechWorld with Nana', type: 'Explainer', tags: ['backend', 'lead'], skills: [71] },
  { title: 'Simple Made Easy', channel: 'Rich Hickey', type: 'Talk', tags: ['backend', 'lead'], skills: [71] },
  { title: 'Being Glue', channel: 'Tanya Reilly', type: 'Talk', tags: ['lead'], skills: [60, 231] },
  { title: 'Playwright tutorial for beginners', channel: 'Playwright', type: 'Tutorial', tags: ['qa', 'frontend'], skills: [521] },
  { title: 'The Magic Tricks of Testing', channel: 'Sandi Metz', type: 'Talk', tags: ['qa', 'backend'], skills: [414, 452] },
  { title: 'React Course – Beginner’s Tutorial', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['frontend'], skills: [9] },
  { title: 'TypeScript Tutorial for Beginners', channel: 'Programming with Mosh', type: 'Tutorial', tags: ['frontend', 'qa'], skills: [26] },
  { title: 'CSS Tutorial – Zero to Hero', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['frontend'], skills: [22] },
  { title: 'Figma tutorial for beginners', channel: 'Figma', type: 'Tutorial', tags: ['frontend', 'mobile'], skills: [118] },
  { title: 'Flutter Course for Beginners', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['mobile'], skills: [42, 186] },
  { title: 'Learn Go Programming – Golang Tutorial for Beginners', channel: 'freeCodeCamp', type: 'Tutorial', tags: ['backend'], skills: [52] }
];

WP.ARTICLES = [
  { title: 'Get started with Docker', source: 'docs.docker.com', url: 'https://docs.docker.com/get-started/', tags: ['devops', 'backend'], skills: [13], why: 'The official hands-on path from first container to compose.' },
  { title: 'Learn Kubernetes Basics', source: 'kubernetes.io', url: 'https://kubernetes.io/docs/tutorials/kubernetes-basics/', tags: ['devops'], skills: [88], why: 'Interactive modules covering deploy, expose, scale and update.' },
  { title: 'Terraform tutorials', source: 'developer.hashicorp.com', url: 'https://developer.hashicorp.com/terraform/tutorials', tags: ['devops'], skills: [152], why: 'Guided labs for the core workflow: init, plan, apply.' },
  { title: 'Google SRE Book', source: 'sre.google', url: 'https://sre.google/sre-book/table-of-contents/', tags: ['devops', 'lead'], skills: [134, 88], why: 'Chapters on SLOs, incident response and post-mortems — read selectively.' },
  { title: 'The Twelve-Factor App', source: '12factor.net', url: 'https://12factor.net/', tags: ['backend', 'devops'], skills: [71, 13], why: 'A 20-minute read that still shapes how services are built and deployed.' },
  { title: 'Microservices', source: 'martinfowler.com', url: 'https://martinfowler.com/articles/microservices.html', tags: ['backend', 'lead'], skills: [71], why: 'The reference definition, with honest trade-offs.' },
  { title: 'The Practical Test Pyramid', source: 'martinfowler.com', url: 'https://martinfowler.com/articles/practical-test-pyramid.html', tags: ['qa', 'backend'], skills: [414, 452], why: 'Where to invest in unit, service and UI tests.' },
  { title: 'Use The Index, Luke', source: 'use-the-index-luke.com', url: 'https://use-the-index-luke.com/', tags: ['backend', 'data'], skills: [14, 92], why: 'SQL indexing explained for developers — fastest way to level up on databases.' },
  { title: 'Building effective agents', source: 'anthropic.com', url: 'https://www.anthropic.com/engineering/building-effective-agents', tags: ['ai'], skills: [1574, 558, 1319], why: 'Practical patterns for workflows vs. agents, and when to keep things simple.' },
  { title: 'Prompt engineering overview', source: 'docs.claude.com', url: 'https://docs.claude.com/en/docs/build-with-claude/prompt-engineering/overview', tags: ['ai'], skills: [559, 1628], why: 'Techniques you can apply immediately: clarity, examples, structure.' },
  { title: 'Patterns for Building LLM-based Systems & Products', source: 'eugeneyan.com', url: 'https://eugeneyan.com/writing/llm-patterns/', tags: ['ai'], skills: [1319, 1574], why: 'Evals, RAG, guardrails and caching — the production checklist.' },
  { title: 'FastAPI tutorial – user guide', source: 'fastapi.tiangolo.com', url: 'https://fastapi.tiangolo.com/tutorial/', tags: ['ai', 'backend'], skills: [430, 75], why: 'Excellent docs; the first four pages get you shipping.' },
  { title: '10 minutes to pandas', source: 'pandas.pydata.org', url: 'https://pandas.pydata.org/docs/user_guide/10min.html', tags: ['data', 'ai'], skills: [173], why: 'A fast, runnable orientation to DataFrames.' },
  { title: 'Playwright: Getting started', source: 'playwright.dev', url: 'https://playwright.dev/docs/intro', tags: ['qa', 'frontend'], skills: [521], why: 'Install, record, run — you can have a passing test in 15 minutes.' },
  { title: 'Learn React', source: 'react.dev', url: 'https://react.dev/learn', tags: ['frontend'], skills: [9], why: 'The current official tutorial, built around thinking in components.' },
  { title: 'Learn Next.js', source: 'nextjs.org', url: 'https://nextjs.org/learn', tags: ['frontend'], skills: [113], why: 'A guided dashboard app that covers routing, data and deployment.' },
  { title: 'web.dev Learn', source: 'web.dev', url: 'https://web.dev/learn', tags: ['frontend'], skills: [22, 21], why: 'Structured CSS, HTML and performance courses by the Chrome team.' },
  { title: 'A Tour of Go', source: 'go.dev', url: 'https://go.dev/tour/', tags: ['backend'], skills: [52], why: 'Interactive, runs in the browser; finish it in an evening.' },
  { title: 'Flutter codelabs', source: 'docs.flutter.dev', url: 'https://docs.flutter.dev/codelabs', tags: ['mobile'], skills: [42, 186], why: 'Short, guided builds — start with the first app codelab.' },
  { title: 'Staff archetypes', source: 'staffeng.com', url: 'https://staffeng.com/guides/staff-archetypes/', tags: ['lead', 'backend'], skills: [60], why: 'Four shapes senior technical leadership takes — helps you choose yours.' },
  { title: 'Software Engineering at Google', source: 'abseil.io', url: 'https://abseil.io/resources/swe-book', tags: ['lead', 'backend', 'qa'], skills: [233, 414], why: 'Free book on culture, process and tooling at scale.' },
  { title: 'The Scrum Guide', source: 'scrumguides.org', url: 'https://scrumguides.org/', tags: ['lead'], skills: [232, 231], why: 'The short, authoritative source — worth reading once in full.' },
  { title: 'GitHub Actions quickstart', source: 'docs.github.com', url: 'https://docs.github.com/en/actions/quickstart', tags: ['devops', 'qa'], skills: [1183], why: 'Your first workflow in five minutes.' },
  { title: 'The Missing Semester', source: 'missing.csail.mit.edu', url: 'https://missing.csail.mit.edu/', tags: ['devops', 'backend'], skills: [204, 97, 233], why: 'Shell, editors, Git and debugging — the tools that compound.' }
];

/* Spotify embed ids (editorial playlists). If one fails to load the widget offers an “Open in Spotify” link. */
WP.PLAYLISTS = [
  { id: '37i9dQZF1DWXLeA8Omikj7', name: 'Brain Food', mood: 'learn', blurb: 'Gentle, mostly instrumental — good for reading docs and watching tutorials.' },
  { id: '37i9dQZF1DX9sIqqvKsjG8', name: 'Instrumental Study', mood: 'learn', blurb: 'Steady and unobtrusive for note-taking.' },
  { id: '37i9dQZF1DWZeKCadgRdKQ', name: 'Deep Focus', mood: 'build', blurb: 'Long ambient stretches for heads-down building.' },
  { id: '37i9dQZF1DWWQRwui0ExPn', name: 'lofi beats', mood: 'build', blurb: 'Relaxed rhythm for debugging marathons.' },
  { id: '37i9dQZF1DX76Wlfdnj7AP', name: 'Beast Mode', mood: 'practice', blurb: 'Energy for drills, katas and timed exercises.' },
  { id: '37i9dQZF1DX4sWSpwq3LiO', name: 'Peaceful Piano', mood: 'review', blurb: 'Calm for reviewing, writing design notes and reflecting.' }
];
WP.MOODS = { learn: 'Learn', build: 'Build', practice: 'Practice', review: 'Review' };
