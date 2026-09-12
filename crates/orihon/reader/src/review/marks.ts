import { createContext, useContext } from "react";

export const ReviewMarks = createContext<ReadonlySet<string>>(new Set());

export const useCommented = (id: string): boolean => {
  const marks = useContext(ReviewMarks);
  return Boolean(id) && marks.has(id);
};
