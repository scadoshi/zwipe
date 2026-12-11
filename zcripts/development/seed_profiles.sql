-- Stand-in commander profiles for a local database, so commander suggestions
-- and Home's suggested commander have something to rank. Every commander
-- with synergy rows gets an even weight over its own oracle tags. Rows
-- already there are kept.
INSERT INTO commander_tag_profiles (oracle_id, profile)
SELECT cs.oracle_id, jsonb_object_agg(t.oracle_tag, 1.0 / n.tags)
FROM commander_synergy cs
JOIN card_oracle_tags t ON t.oracle_id = cs.oracle_id
JOIN LATERAL (
    SELECT count(*)::float8 AS tags
    FROM card_oracle_tags x
    WHERE x.oracle_id = cs.oracle_id
) n ON true
GROUP BY cs.oracle_id
ON CONFLICT (oracle_id) DO NOTHING;
