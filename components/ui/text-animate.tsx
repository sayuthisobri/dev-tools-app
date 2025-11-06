'use client'

import React, {forwardRef, useRef} from 'react'
import {HTMLMotionProps, motion} from 'framer-motion'
import {cn} from '@/lib/utils'

export type AnimationType =
  | 'fadeIn'
  | 'fadeInUp'
  | 'popIn'
  | 'shiftInUp'
  | 'rollIn'
  | 'whipIn'
  | 'whipInUp'
  | 'calmInUp'

export interface TextAnimationProps extends HTMLMotionProps<'div'> {
  children: string
  type?: AnimationType
  delay?: number
  duration?: number,
}

const animationVariants = {
  fadeIn: {
    container: {
      hidden: {opacity: 0},
      visible: (i: number = 1) => ({
        opacity: 1,
        transition: {staggerChildren: 0.05, delayChildren: i * 0.3},
      }),
    },
    child: {
      visible: {
        opacity: 1,
        y: [0, -10, 0],
        transition: {
          type: 'spring' as const,
          damping: 12,
          stiffness: 100,
        },
      },
      hidden: {opacity: 0, y: 10},
    },
  },
  fadeInUp: {
    container: {
      hidden: {opacity: 0},
      visible: {
        opacity: 1,
        transition: {staggerChildren: 0.1, delayChildren: 0.2},
      },
    },
    child: {
      visible: {opacity: 1, y: 0, transition: {duration: 0.5}},
      hidden: {opacity: 0, y: 20},
    },
  },
  popIn: {
    container: {
      hidden: {scale: 0},
      visible: {
        scale: 1,
        transition: {staggerChildren: 0.05, delayChildren: 0.2},
      },
    },
    child: {
      visible: {
        opacity: 1,
        scale: 1.1,
        transition: {type: 'spring' as const, damping: 15, stiffness: 400},
      },
      hidden: {opacity: 0, scale: 0},
    },
  },
  calmInUp: {
    container: {
      hidden: {},
      visible: (i: number = 1) => ({
        transition: {staggerChildren: 0.01, delayChildren: 0.2 * i},
      }),
    },
    child: {
      hidden: {
        y: '200%',
      },
      visible: {
        y: 0,
      },
    },
  },
  shiftInUp: {
    container: {
      hidden: {},
      visible: (i: number = 1) => ({
        transition: {staggerChildren: 0.01, delayChildren: 0.2 * i},
      }),
    },
    child: {
      hidden: {
        y: '100%', // Starting from below but not too far to ensure a dramatic but manageable shift.
      },
      visible: {
        y: 0,
      },
    },
  },

  whipInUp: {
    container: {
      hidden: {},
      visible: (i: number = 1) => ({
        transition: {staggerChildren: 0.01, delayChildren: 0.2 * i},
      }),
    },
    child: {
      hidden: {
        y: '200%',
      },
      visible: {
        y: 0,
      },
    },
  },
  rollIn: {
    container: {
      hidden: {},
      visible: {},
    },
    child: {
      hidden: {
        opacity: 0,
        y: `0.25em`,
      },
      visible: {
        opacity: 1,
        y: `0em`,
      },
    },
  },
  whipIn: {
    container: {
      hidden: {},
      visible: {},
    },
    child: {
      hidden: {
        opacity: 0,
        y: `0.35em`,
      },
      visible: {
        opacity: 1,
        y: `0em`,
      },
    },
  },
}

// noinspection JSUnusedGlobalSymbols
export const TextAnimate = forwardRef<HTMLDivElement, TextAnimationProps>((
  {
    children,
    type = 'whipInUp',
    className,
    ...props
  }: TextAnimationProps, 
  ref
) => {
  //   const { ref, inView } = useInView({
  //     threshold: 0.5,
  //     triggerOnce: true,
  //   });

  const internalRef = useRef<HTMLDivElement>(null)
  const combinedRef = ref || internalRef
  
  // const isInView = useInView(ref, {once: true})

  const letters = Array.from(children)
  const {container, child} = animationVariants[type]

  // const ctrls = useAnimation()

  //   useEffect(() => {
  //     if (isInView) {
  //       ctrls.start("visible");
  //     }
  //     if (!isInView) {
  //       ctrls.start("hidden");
  //     }
  //   }, [ctrls, isInView]);

  if (type === 'rollIn' || type === 'whipIn') {
    return (
      <h2 ref={combinedRef} className={cn(className)}>
        {children.split(' ').map((word, index) => {
          return (
            <motion.span
              ref={internalRef}
              className="inline-block mr-[0.25em] whitespace-nowrap"
              aria-hidden="true"
              key={index}
              initial="hidden"
              animate="visible"
              variants={container}
              transition={{
                delayChildren: index * 0.13,
                // delayChildren: index * 0.35,
                staggerChildren: 0.025,
                // staggerChildren: 0.05,
              }}
            >
              {word.split('').map((character, index) => {
                return (
                  <motion.span
                    aria-hidden="true"
                    key={index}
                    variants={child}
                    className="inline-block -mr-[0.01em]"
                  >
                    {character}
                  </motion.span>
                )
              })}
            </motion.span>
          )
        })}
      </h2>
    )
  }

  return (
    <motion.h2
      ref={combinedRef}
      style={{display: 'flex', overflow: 'hidden'}}
      role="heading"
      variants={container}
      initial="hidden"
      animate="visible"
      className={cn(className)}
      {...props}
    >
      {letters.map((letter, index) => (
        <motion.span key={index} variants={child}>
          {letter === ' ' ? '\u00A0' : letter}
        </motion.span>
      ))}
    </motion.h2>
  )
})

TextAnimate.displayName = 'TextAnimate'
