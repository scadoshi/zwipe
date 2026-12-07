-- Zwipe themes: "which themes do people actually use?"
--
-- Users per theme and light/dark mode, for all accounts and for accounts
-- active in the last 30 days. Feeds the theme trim in the UI overhaul.
--
--   psql "$DATABASE_URL" -f zcripts/metrics/themes.sql
--   sudo -u postgres psql zwipe -f zcripts/metrics/themes.sql
--
-- Read-only. Windows are UTC. Prints counts only, no user ids or names.
-- Users who never opened settings keep the default (gruvbox, dark).

\pset border 2
\pset null '·'
\timing off
SET TIME ZONE 'UTC';

\echo
\echo ════════════════════════════════════════════════════════════════
\echo  ZWIPE THEMES
\echo ════════════════════════════════════════════════════════════════
SELECT now() AS generated_at_utc;

\echo
\echo ── 1. USERS PER THEME — all accounts vs active in the last 30 days ──
SELECT s.theme,
       count(*) AS all_users,
       count(*) FILTER (WHERE u.last_active_at >= now() - interval '30 days') AS active_30d,
       count(*) FILTER (WHERE s.updated_at > s.created_at) AS changed_settings
FROM user_settings s
JOIN users u ON u.id = s.user_id
GROUP BY s.theme
ORDER BY active_30d DESC, all_users DESC, s.theme;

\echo
\echo ── 2. DARK VS LIGHT — active in the last 30 days ──
SELECT CASE WHEN s.dark_mode THEN 'dark' ELSE 'light' END AS mode,
       count(*) AS active_30d
FROM user_settings s
JOIN users u ON u.id = s.user_id
WHERE u.last_active_at >= now() - interval '30 days'
GROUP BY 1
ORDER BY 2 DESC;

\echo
\echo ── 3. THEME + MODE — active in the last 30 days ──
SELECT s.theme,
       CASE WHEN s.dark_mode THEN 'dark' ELSE 'light' END AS mode,
       count(*) AS active_30d
FROM user_settings s
JOIN users u ON u.id = s.user_id
WHERE u.last_active_at >= now() - interval '30 days'
GROUP BY 1, 2
ORDER BY 3 DESC, 1, 2;

\echo
\echo ── 4. USERS WITH NO SETTINGS ROW (on the default) ──
SELECT count(*) AS users_without_settings
FROM users u
WHERE NOT EXISTS (SELECT 1 FROM user_settings s WHERE s.user_id = u.id);
