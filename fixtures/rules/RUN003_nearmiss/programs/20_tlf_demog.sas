/* Produces the demographics table. */
proc report data=adam.adsl nowd;
   column trt01p age;
run;
