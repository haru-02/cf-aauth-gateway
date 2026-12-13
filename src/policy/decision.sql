SELECT id,
       CASE WHEN blocked = 1 OR suspended_until > ?3 THEN 403
            WHEN attempts > 3 THEN 429 ELSE 200 END AS status,
       MAX(1, window_end - ?3) AS retry_after
FROM agents WHERE issuer = ?1 AND subject = ?2;
