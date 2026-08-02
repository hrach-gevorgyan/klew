/* A parameter resolves to the value at the call site, and differently at each
   call site. One macro definition, three distinct sets of edges. A default
   value applies where the caller omits the parameter. */

%macro derive(inds=, outds=, lib=work);

   data &lib..&outds;
      set &inds;
      length flag $ 1;
      flag = "Y";
   run;

%mend derive;

%derive(inds=sdtm.dm, outds=dm_flagged);
%derive(inds=sdtm.ae, outds=ae_flagged, lib=adam);
%derive(inds=&runtime_source, outds=unknown_source);
