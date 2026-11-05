# A ROSM-2 fixture (#324): --evaluate records the include of this file and never
# loads it. Loading it stops the evaluation with this error.
raise RuntimeError('the gz_sim.launch.py include was loaded')
