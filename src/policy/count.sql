UPDATE agents SET
    attempts = attempts + 1,
    suspended_until = CASE WHEN attempts = 6 THEN ?3 + 600 ELSE suspended_until END,
    blocked = CASE WHEN attempts = 6 AND last_suspension > ?3 - 86400 THEN 1 ELSE blocked END,
    last_suspension = CASE WHEN attempts = 6 THEN ?3 ELSE last_suspension END
WHERE issuer = ?1 AND subject = ?2 AND blocked = 0 AND suspended_until <= ?3;
