use crate::domain::SkillId;

pub struct SeedRole {
    pub name: &'static str,
    pub description: &'static str,
    pub skills: &'static [(SkillId, u8)],
}

/// Goal presets. Levels are 1 (touch) to 5 (expert); ids come from skills.json.
pub const ROLES: &[SeedRole] = &[
    SeedRole {
        name: "Senior Backend Engineer",
        description: "Owns services end to end: API design, data, deployment.",
        skills: &[
            (221, 4), // API
            (377, 4), // REST API
            (92, 5),  // SQL
            (14, 4),  // PostgreSQL
            (19, 3),  // Redis
            (13, 3),  // Docker
            (71, 3),  // Microservices
            (233, 4), // Git
            (204, 3), // Linux
        ],
    },
    SeedRole {
        name: "Frontend Engineer",
        description: "Builds interfaces that ship, with types and tests.",
        skills: &[
            (7, 4),    // JavaScript
            (26, 4),   // TypeScript
            (10, 4),   // Vue.js
            (22, 3),   // CSS
            (21, 3),   // HTML
            (1159, 3), // Vite
            (221, 2),  // API
        ],
    },
    SeedRole {
        name: "Data Engineer",
        description: "Moves data from sources to models people can query.",
        skills: &[
            (179, 4), // Data Engineering
            (92, 4),  // SQL
            (75, 4),  // Python
            (173, 3), // Pandas
            (167, 2), // NumPy
            (17, 2),  // AWS
            (177, 2), // DevOps
        ],
    },
    SeedRole {
        name: "AI Engineer",
        description: "Puts models behind products: retrieval, prompts, evaluation.",
        skills: &[
            (1336, 4), // AI
            (1574, 3), // AI Engineering
            (1319, 3), // RAG
            (558, 3),  // OpenAI API
            (559, 3),  // Prompt Engineering
            (612, 2),  // LangChain
            (75, 3),   // Python
            (221, 3),  // API
        ],
    },
    SeedRole {
        name: "DevOps Engineer",
        description: "Keeps systems running: containers, clusters, pipelines.",
        skills: &[
            (177, 4),  // DevOps
            (13, 4),   // Docker
            (88, 3),   // Kubernetes
            (152, 3),  // Terraform
            (204, 3),  // Linux
            (1183, 2), // GitHub Actions
            (17, 3),   // AWS
        ],
    },
];
