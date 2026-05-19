import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import ServersPage from "./pages/servers-page";
import { AppLayout } from "./components/layout/app-layout";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      refetchOnWindowFocus: false,
      retry: 1,
      staleTime: 30000,
    },
  },
});

function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AppLayout>
        <ServersPage />
      </AppLayout>
    </QueryClientProvider>
  );
}

export default App;
