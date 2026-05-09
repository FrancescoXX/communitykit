import { auth } from "@clerk/nextjs/server";
import { redirect } from "next/navigation";
import { UserButton } from "@clerk/nextjs";

const API = process.env.NEXT_PUBLIC_API_URL;

type MeResponse = {
  authenticated: boolean;
  user: {
    id: string;
    clerk_user_id: string;
    created_at: string;
    updated_at: string;
  };
};

async function fetchPublic() {
  const res = await fetch(`${API}/api/public`, { cache: "no-store" });
  if (!res.ok) throw new Error(`/api/public returned ${res.status}`);
  return res.json() as Promise<{ message: string }>;
}

async function fetchMe(token: string) {
  const res = await fetch(`${API}/api/me`, {
    cache: "no-store",
    headers: { Authorization: `Bearer ${token}` },
  });
  if (!res.ok) throw new Error(`/api/me returned ${res.status}`);
  return res.json() as Promise<MeResponse>;
}

export default async function DashboardPage() {
  const { userId, getToken } = await auth();
  if (!userId) redirect("/sign-in");

  let publicMessage = "Could not reach API.";
  let publicError: string | null = null;
  try {
    const data = await fetchPublic();
    publicMessage = data.message;
  } catch (e) {
    publicError = e instanceof Error ? e.message : "Unknown error";
  }

  let user: MeResponse["user"] | null = null;
  let meError: string | null = null;
  try {
    const token = await getToken();
    if (token) {
      const me = await fetchMe(token);
      user = me.user;
    } else {
      meError = "No session token available.";
    }
  } catch (e) {
    meError = e instanceof Error ? e.message : "Unknown error";
  }

  return (
    <main style={{ fontFamily: "sans-serif", padding: "2rem" }}>
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          marginBottom: "1.5rem",
        }}
      >
        <h1 style={{ margin: 0 }}>Dashboard</h1>
        <UserButton />
      </div>

      <p>
        <strong>/api/public:</strong>{" "}
        {publicError ? (
          <span style={{ color: "red" }}>{publicError}</span>
        ) : (
          publicMessage
        )}
      </p>

      <hr style={{ margin: "1.5rem 0" }} />

      {meError ? (
        <p style={{ color: "red" }}>
          <strong>API error:</strong> {meError}
        </p>
      ) : user ? (
        <table style={{ borderCollapse: "collapse", width: "100%" }}>
          <tbody>
            <tr>
              <td style={labelStyle}>Database ID</td>
              <td><code>{user.id}</code></td>
            </tr>
            <tr>
              <td style={labelStyle}>Clerk user ID</td>
              <td><code>{user.clerk_user_id}</code></td>
            </tr>
            <tr>
              <td style={labelStyle}>Created at</td>
              <td>{new Date(user.created_at).toLocaleString()}</td>
            </tr>
            <tr>
              <td style={labelStyle}>Updated at</td>
              <td>{new Date(user.updated_at).toLocaleString()}</td>
            </tr>
          </tbody>
        </table>
      ) : (
        <p>Loading user data…</p>
      )}
    </main>
  );
}

const labelStyle: React.CSSProperties = {
  fontWeight: "bold",
  paddingRight: "1.5rem",
  paddingBottom: "0.5rem",
  verticalAlign: "top",
  whiteSpace: "nowrap",
};
