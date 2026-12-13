UPDATE agents SET window_end = ?3 + 60, attempts = 0
WHERE issuer = ?1 AND subject = ?2
  AND blocked = 0 AND suspended_until <= ?3 AND window_end <= ?3;
