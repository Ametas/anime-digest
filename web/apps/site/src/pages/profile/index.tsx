import { ProfileScreen } from '../../features/profile';
import { profileSlots } from './slots';

export function ProfilePage() {
  return (
    <main>
      <ProfileScreen slots={profileSlots} />
    </main>
  );
}
