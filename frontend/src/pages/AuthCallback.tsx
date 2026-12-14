import { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Loader2 } from 'lucide-react';
import { useAuth } from '@/context/auth';
import { setSessionToken } from '@/lib/authToken';

function tokenFromHash(hash: string): string | null {
  const raw = hash.startsWith('#') ? hash.slice(1) : hash;
  const params = new URLSearchParams(raw);
  const token = params.get('token');
  return token && token.trim() ? token.trim() : null;
}

export default function AuthCallback() {
  const { refresh } = useAuth();
  const navigate = useNavigate();
  const handled = useRef(false);
  const [message, setMessage] = useState('Completing sign-in…');

  useEffect(() => {
    if (handled.current) {
      return;
    }
    handled.current = true;

    const token = tokenFromHash(window.location.hash);
    if (!token) {
      setMessage('Sign-in response was missing a session token.');
      navigate('/login?error=missing_session_token', { replace: true });
      return;
    }

    setSessionToken(token);
    // Remove the token from the address bar and history before continuing.
    window.history.replaceState(null, '', window.location.pathname);

    void refresh()
      .then(() => navigate('/dashboard', { replace: true }))
      .catch(() => navigate('/login?error=session_verification_failed', { replace: true }));
  }, [navigate, refresh]);

  return (
    <div className="min-h-screen bg-obsidian-black text-obsidian-white font-sora flex items-center justify-center px-4">
      <div className="bento-card flex items-center gap-3 !px-6 !py-4 text-sm">
        <Loader2 size={18} className="animate-spin text-obsidian-copper" />
        <span>{message}</span>
      </div>
    </div>
  );
}
