import { useEffect, useState } from "react";
import type { Dispatch, SetStateAction } from "react";

/** Estado que se persiste en `localStorage` y sobrevive a reinicios. */
export function usePersistedState<T>(
  key: string,
  initial: T,
): [T, Dispatch<SetStateAction<T>>] {
  const [value, setValue] = useState<T>(() => {
    try {
      const raw = localStorage.getItem(key);
      if (raw != null) return JSON.parse(raw) as T;
    } catch {
      /* valor inválido o localStorage no disponible: usar el inicial */
    }
    return initial;
  });

  useEffect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(value));
    } catch {
      /* ignorar errores de almacenamiento */
    }
  }, [key, value]);

  return [value, setValue];
}