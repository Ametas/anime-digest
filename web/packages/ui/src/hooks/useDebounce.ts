import { useEffect, useState } from 'react';

/** Значение, которое «догоняет» входное через `delay` мс тишины: для строки поиска, чтобы не слать запрос на каждую букву. Один на проект. */
export function useDebounce<T>(value: T, delay = 300): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const id = setTimeout(() => setSettled(value), delay);
    return () => clearTimeout(id);
  }, [value, delay]);
  return settled;
}
