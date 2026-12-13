INSERT INTO agents (issuer, subject, registered_at)
SELECT ?1, ?2, ?3
WHERE NOT EXISTS (SELECT 1 FROM agents WHERE issuer = ?1 AND subject = ?2)
  AND (SELECT COUNT(*) FROM agents
       WHERE issuer = ?1 AND registered_at > ?3 - 60) < 10
ON CONFLICT (issuer, subject) DO NOTHING;
