import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import {
  listServers,
  getServer,
  createServer,
  updateServer,
  deleteServer,
} from "@/lib/tauri";
import { useServerStore } from "@/stores/server-store";
import type { ServerConfig } from "@/lib/constants";

/** Fetch and cache the list of servers. */
export function useServers() {
  const setServers = useServerStore((s) => s.setServers);
  return useQuery({
    queryKey: ["servers"],
    queryFn: async () => {
      const servers = await listServers();
      setServers(servers);
      return servers;
    },
  });
}

/** Get a single server by ID. */
export function useServer(id: number) {
  return useQuery({
    queryKey: ["servers", id],
    queryFn: () => getServer(id),
    enabled: id > 0,
  });
}

/** Create a new server. */
export function useCreateServer() {
  const queryClient = useQueryClient();
  const addServer = useServerStore((s) => s.addServer);
  return useMutation({
    mutationFn: createServer,
    onSuccess: (server: ServerConfig) => {
      addServer(server);
      queryClient.invalidateQueries({ queryKey: ["servers"] });
    },
  });
}

/** Update an existing server. */
export function useUpdateServer() {
  const queryClient = useQueryClient();
  const updateServerStore = useServerStore((s) => s.updateServer);
  return useMutation({
    mutationFn: ({ id, data }: { id: number; data: Partial<ServerConfig> }) =>
      updateServer(id, data),
    onSuccess: (server: ServerConfig) => {
      updateServerStore(server.id, server);
      queryClient.invalidateQueries({ queryKey: ["servers"] });
    },
  });
}

/** Delete a server. */
export function useDeleteServer() {
  const queryClient = useQueryClient();
  const removeServer = useServerStore((s) => s.removeServer);
  return useMutation({
    mutationFn: deleteServer,
    onSuccess: (_: void, id: number) => {
      removeServer(id);
      queryClient.invalidateQueries({ queryKey: ["servers"] });
    },
  });
}
