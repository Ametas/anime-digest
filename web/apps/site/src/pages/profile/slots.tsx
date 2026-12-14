import { AchievementShelf, type Shelf } from '../../features/achievements';
import type { ProfileSlots } from '../../features/profile';

/** Что страницы кладут в слоты профиля. Профиль не импортирует другие фичи: собирают страницы (свой профиль и профиль друга одинаково). */
export const profileSlots: ProfileSlots = {
  achievements: (shelf: Shelf, self: boolean) => <AchievementShelf shelf={shelf} self={self} />,
};
