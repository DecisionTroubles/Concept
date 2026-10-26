declare module 'd3-force-3d' {
  export interface Simulation<N> {
    force(name: string, force: unknown): Simulation<N>
    stop(): Simulation<N>
    tick(): Simulation<N>
  }
  interface LinkForce {
    id(accessor: (node: { id: string }) => string): LinkForce
    distance(
      accessor:
        | number
        | ((link: {
            source: { id: string; x: number; y: number; z: number } | string
            target: { id: string; x: number; y: number; z: number } | string
          }) => number)
    ): LinkForce
    strength(value: number): LinkForce
  }
  export function forceSimulation<N>(nodes: N[], dimensions: number): Simulation<N>
  export function forceManyBody(): { strength(value: number): unknown }
  export function forceLink(links: { source: string; target: string }[]): LinkForce
  export function forceCenter(x: number, y: number, z: number): unknown
}
