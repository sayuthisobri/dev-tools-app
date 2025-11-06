const isProd = process.env.NODE_ENV === 'production';

const internalHost = process.env.TAURI_DEV_HOST || 'localhost';

/**
 * Next.js Configuration for Tauri Integration
 * Compatible with Next.js 14-16
 *
 * Key features:
 * - Static export for Tauri compatibility
 * - Optimized bundle splitting
 * - Enhanced security headers
 * - Production optimizations
 */
const nextConfig = {
  // Static export for Tauri
  output: 'export',
  
  images: {
    unoptimized: true,
  },

  assetPrefix: isProd ? "" : `http://${internalHost}:3000`,

  // Compatible experimental features
  experimental: {
    optimizePackageImports: [
      'lucide-react',
      '@radix-ui/react-accordion',
      '@radix-ui/react-dialog',
      '@radix-ui/react-dropdown-menu',
      '@radix-ui/react-popover',
      '@radix-ui/react-select',
      '@radix-ui/react-tabs',
      '@radix-ui/react-toast',
      'framer-motion'
    ],
  },

  // External packages for server components
  serverExternalPackages: [],

  // Compiler optimizations
  compiler: {
    removeConsole: isProd ? {
      exclude: ['error', 'warn']
    } : false,
  },

  // Turbopack configuration (required for Next.js 16+)
  turbopack: {},

  // Build optimizations
  webpack: (config, { dev, isServer }) => {
    if (!dev && !isServer) {
      config.optimization.splitChunks = {
        chunks: 'all',
        cacheGroups: {
          vendor: {
            test: /[\\/]node_modules[\\/]/,
            name: 'vendors',
            chunks: 'all',
          },
          ui: {
            test: /[\\/]components[\\/]ui[\\/]/,
            name: 'ui',
            chunks: 'all',
            enforce: true,
          },
        },
      };
    }
    
    return config;
  },

  // Security and performance headers
  // async headers() {
  //   return [
  //     {
  //       source: '/:path*',
  //       headers: [
  //         {
  //           key: 'X-Content-Type-Options',
  //           value: 'nosniff',
  //         },
  //         {
  //           key: 'Referrer-Policy',
  //           value: 'origin-when-cross-origin',
  //         },
  //       ],
  //     },
  //   ];
  // },

  // Compression for production
  compress: true,
};

export default nextConfig;