"use client";
import * as React from "react";
import { forwardRef } from "react";
import { cva, type VariantProps } from "class-variance-authority";

import { cn } from "@/lib/utils";
import { motion, MotionProps } from "framer-motion";

const inputVariants = cva(
  "flex w-full rounded-md border border-gray-200 bg-background/40 px-3 py-2 text-base ring-offset-background file:border-0 file:bg-transparent file:text-sm file:font-medium file:text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 md:text-sm hover:shadow-sm shadow-red-100 focus:aria-[invalid=true]:ring-destructive aria-[invalid=true]:border-destructive",
  {
    variants: {
      size: {
        default: "h-10",
        sm: "h-8 rounded-md",
        lg: "h-11 rounded-md",
      },
    },
    defaultVariants: {
      size: "default",
    },
  }
);

export interface InputProps
  extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'size'>,
    VariantProps<typeof inputVariants> {}

const NormalInput = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className, size, ...props }, ref) => {
    return (
      <input
        className={cn(inputVariants({ size, className }))}
        ref={ref}
        {...props}
      />
    );
  }
);
NormalInput.displayName = "Input";

const AnimatedInput_ = motion.create(NormalInput);

const Input = forwardRef<HTMLInputElement, MotionProps & InputProps>(
  ({ whileHover, whileTap, ...props }, ref) => {
    return (
      <AnimatedInput_
        ref={ref}
        whileHover={
          whileHover ?? {
            transition: { duration: 0.1, type: "spring" },
            boxShadow: "0 0 3px 1px hsl(var(--twc-gray-600) / .3)",
          }
        }
        whileFocus={
          whileHover ?? {
            transition: { duration: 0.1, type: "spring" },
            boxShadow: "0 0 3px 1px hsl(var(--twc-gray-600) / .3)",
          }
        }
        whileTap={
          whileTap ?? {
            transition: { duration: 0.1, type: "spring" },
            boxShadow: "0 0 3px 1px hsl(var(--twc-gray-600) / .3)",
          }
        }
        {...props}
      />
    );
  }
);

export { Input, NormalInput, inputVariants };
